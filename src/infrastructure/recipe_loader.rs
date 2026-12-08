use crate::domain::crafting::RecipeCatalog;
use std::fs;
use std::path::Path;

const DEFAULT_RECIPES_JSON: &str = include_str!("../../assets/data/recipes.json");

pub fn load_recipe_catalog() -> RecipeCatalog {
    let external_path = Path::new("assets/data/recipes.json");

    if let Ok(content) = fs::read_to_string(external_path) {
        match RecipeCatalog::from_json_str(&content) {
            Ok(catalog) => return catalog,
            Err(err) => eprintln!("[AVISO] {err}. Usando receitas embutidas."),
        }
    }

    RecipeCatalog::from_json_str(DEFAULT_RECIPES_JSON)
        .expect("O arquivo embutido assets/data/recipes.json contém JSON inválido")
}
