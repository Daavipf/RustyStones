use std::fs;

use super::inventory::CRAFT_GRID_MAX;
use super::item::{ItemId, ItemStack};

const EMBEDDED_RECIPES_JSON: &str = include_str!("../../assets/recipes.json");

#[derive(Clone, Debug)]
pub struct Recipe {
    pub name: String,
    pub grid_size: usize,
    pub pattern: Vec<Option<ItemId>>, // tamanho grid_size * grid_size
    pub output: ItemStack,
}

#[derive(Default)]
pub struct RecipeCatalog {
    pub recipes: Vec<Recipe>,
}

impl RecipeCatalog {
    pub fn load() -> Self {
        let json_text = fs::read_to_string("assets/recipes.json")
            .unwrap_or_else(|_| EMBEDDED_RECIPES_JSON.to_string());
        let recipes = parse_recipes_json(&json_text).expect("Failed to parse assets/recipes.json");
        Self { recipes }
    }

    /// Procura a primeira receita compatível com a grade atual (2x2 ou 3x3),
    /// suportando deslocamento (offset) do padrão dentro da grade maior.
    pub fn match_grid(
        &self,
        grid: &[Option<ItemStack>; CRAFT_GRID_MAX],
        dim: usize,
    ) -> Option<ItemStack> {
        if dim == 0 {
            return None;
        }

        // Encontra a bounding box dos itens colocados na grade
        let mut min_r = dim;
        let mut max_r = 0usize;
        let mut min_c = dim;
        let mut max_c = 0usize;
        let mut any = false;

        for r in 0..dim {
            for c in 0..dim {
                if grid[r * 3 + c].is_some() {
                    any = true;
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                    min_c = min_c.min(c);
                    max_c = max_c.max(c);
                }
            }
        }

        if !any {
            return None;
        }

        let used_h = max_r - min_r + 1;
        let used_w = max_c - min_c + 1;

        for recipe in &self.recipes {
            if recipe.grid_size > dim {
                continue;
            }
            if used_h > recipe.grid_size || used_w > recipe.grid_size {
                continue;
            }

            // Testa todos os alinhamentos possíveis da sub-caixa dentro do padrão da receita
            let max_off_r = recipe.grid_size - used_h;
            let max_off_c = recipe.grid_size - used_w;

            for off_r in 0..=max_off_r {
                for off_c in 0..=max_off_c {
                    if Self::matches_at(
                        recipe, grid, dim, min_r, min_c, used_h, used_w, off_r, off_c,
                    ) {
                        return Some(recipe.output);
                    }
                }
            }
        }

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn matches_at(
        recipe: &Recipe,
        grid: &[Option<ItemStack>; CRAFT_GRID_MAX],
        dim: usize,
        min_r: usize,
        min_c: usize,
        used_h: usize,
        used_w: usize,
        off_r: usize,
        off_c: usize,
    ) -> bool {
        let r_dim = recipe.grid_size;

        // 1. Verifica todas as células do padrão da receita
        for rr in 0..r_dim {
            for rc in 0..r_dim {
                let expected = recipe.pattern[rr * r_dim + rc];
                let actual =
                    if rr >= off_r && rr < off_r + used_h && rc >= off_c && rc < off_c + used_w {
                        let gr = min_r + (rr - off_r);
                        let gc = min_c + (rc - off_c);
                        grid[gr * 3 + gc].map(|s| s.item)
                    } else {
                        None
                    };

                if expected != actual {
                    return false;
                }
            }
        }

        // 2. Garante que nenhuma célula ativa fora da sub-caixa ficou sem verificação
        for r in 0..dim {
            for c in 0..dim {
                if (r < min_r || r >= min_r + used_h || c < min_c || c >= min_c + used_w)
                    && grid[r * 3 + c].is_some()
                {
                    return false;
                }
            }
        }

        true
    }
}

// --- Parser JSON minimalista e determinístico (sem dependências externas) ---

#[derive(Clone, Debug)]
enum JsonVal {
    Null,
    Number(usize),
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err("Unexpected EOF".into());
        }
        match self.bytes[self.pos] {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => Ok(JsonVal::Str(self.parse_str()?)),
            b'n' => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Ok(JsonVal::Null)
                } else {
                    Err("Invalid literal".into())
                }
            }
            b'0'..=b'9' => self.parse_num(),
            c => Err(format!("Unexpected byte: {}", c as char)),
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("Expected '\"'".into());
        }
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'"' {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| e.to_string())?
            .to_string();
        self.pos += 1;
        Ok(s)
    }

    fn parse_num(&mut self) -> Result<JsonVal, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        let n = s.parse::<usize>().map_err(|e| e.to_string())?;
        Ok(JsonVal::Number(n))
    }

    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b']') {
                self.pos += 1;
                break;
            }
            items.push(self.parse_val()?);
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b',') {
                self.pos += 1;
            }
        }
        Ok(JsonVal::Array(items))
    }

    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut fields = Vec::new();
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b'}') {
                self.pos += 1;
                break;
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return Err("Expected ':'".into());
            }
            self.pos += 1;
            let val = self.parse_val()?;
            fields.push((key, val));
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b',') {
                self.pos += 1;
            }
        }
        Ok(JsonVal::Object(fields))
    }
}

fn obj_field<'a>(fields: &'a [(String, JsonVal)], key: &str) -> Option<&'a JsonVal> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn parse_recipes_json(src: &str) -> Result<Vec<Recipe>, String> {
    let mut parser = JsonParser::new(src);
    let root = parser.parse_val()?;
    let JsonVal::Object(root_fields) = root else {
        return Err("Root must be JSON object".into());
    };
    let Some(JsonVal::Array(arr)) = obj_field(&root_fields, "recipes") else {
        return Err("Missing 'recipes' array".into());
    };

    let mut out = Vec::with_capacity(arr.len());
    for entry in arr {
        let JsonVal::Object(fields) = entry else {
            continue;
        };
        let name = match obj_field(&fields, "name") {
            Some(JsonVal::Str(s)) => s.clone(),
            _ => "Unnamed".to_string(),
        };
        let grid_size = match obj_field(&fields, "grid_size") {
            Some(JsonVal::Number(n)) => *n,
            _ => return Err("Missing grid_size".into()),
        };

        let mut pattern = Vec::with_capacity(grid_size * grid_size);
        let Some(JsonVal::Array(rows)) = obj_field(&fields, "pattern") else {
            return Err("Missing pattern".into());
        };
        for row in rows {
            let JsonVal::Array(cols) = row else {
                return Err("Pattern row must be array".into());
            };
            for cell in cols {
                match cell {
                    JsonVal::Null => pattern.push(None),
                    JsonVal::Str(item_name) => {
                        let id = ItemId::from_name(item_name)
                            .ok_or_else(|| format!("Unknown item in recipe: {}", item_name))?;
                        pattern.push(Some(id));
                    }
                    _ => return Err("Invalid cell in recipe pattern".into()),
                }
            }
        }

        let Some(JsonVal::Object(out_fields)) = obj_field(&fields, "output") else {
            return Err("Missing output object".into());
        };
        let out_item = match obj_field(&out_fields, "item") {
            Some(JsonVal::Str(s)) => {
                ItemId::from_name(s).ok_or_else(|| format!("Unknown output item: {}", s))?
            }
            _ => return Err("Missing output.item".into()),
        };
        let out_count = match obj_field(&out_fields, "count") {
            Some(JsonVal::Number(n)) => *n as u8,
            _ => 1,
        };

        out.push(Recipe {
            name,
            grid_size,
            pattern,
            output: ItemStack::new(out_item, out_count),
        });
    }

    Ok(out)
}
