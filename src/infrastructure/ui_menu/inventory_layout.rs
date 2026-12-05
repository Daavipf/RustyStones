use super::UiRect;

/// Layout espacial da grade do inventário e hotbar.
/// Extraído de `renderer.rs` para compartilhar geometria e hit-testing com o restante da UI.
#[derive(Debug, Clone)]
pub struct InventoryLayout {
    // Cole aqui os campos e métodos originais do `InventoryLayout` de `renderer.rs`.
    // Caso utilize tuplas `(x, y, w, h)` para slots, você pode convertê-las ou
    // delegar o hit-test para `UiRect::new(x, y, w, h).contains(mx, my)`.
}
