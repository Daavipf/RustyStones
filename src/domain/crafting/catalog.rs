use super::recipe::CraftingRecipe;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RecipeFileDto {
    recipes: Vec<CraftingRecipe>,
}

#[derive(Debug, Clone, Default)]
pub struct RecipeCatalog {
    recipes: Vec<CraftingRecipe>,
}

impl RecipeCatalog {
    pub fn new(recipes: Vec<CraftingRecipe>) -> Self {
        Self { recipes }
    }

    /// Parseia e valida um catálogo de receitas a partir de texto JSON.
    pub fn from_json_str(json: &str) -> Result<Self, String> {
        let dto: RecipeFileDto = serde_json::from_str(json)
            .map_err(|e| format!("Falha ao parsear JSON de receitas: {e}"))?;

        for recipe in &dto.recipes {
            if let CraftingRecipe::Shaped {
                id,
                width,
                height,
                pattern,
                ..
            } = recipe
            {
                if *width == 0 || *height == 0 || *width > 3 || *height > 3 {
                    return Err(format!(
                        "Receita '{id}' possui dimensões inválidas: {width}x{height}"
                    ));
                }
                if pattern.len() != width * height {
                    return Err(format!(
                        "Receita '{id}' espera {} slots no pattern, mas recebeu {}",
                        width * height,
                        pattern.len()
                    ));
                }
            }
        }

        Ok(Self {
            recipes: dto.recipes,
        })
    }

    #[inline]
    pub fn recipes(&self) -> &[CraftingRecipe] {
        &self.recipes
    }
}
