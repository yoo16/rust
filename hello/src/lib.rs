use wasm_bindgen::prelude::*;

// JavaScript から呼び出せるように公開する
#[wasm_bindgen]
pub fn hello(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello() {
        assert_eq!(hello("Rust"), "Hello, Rust!");
    }
}
