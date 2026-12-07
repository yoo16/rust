import init, { hello } from "../pkg/hello.js";

// wasm の読み込み（最初に1回）
await init();

const nameInput = document.getElementById('user-name');
const helloBtn = document.getElementById('helloBtn');
const result = document.getElementById('result');

helloBtn.addEventListener('click', () => {
    const name = nameInput.value;
    if (!name) {
        result.innerText = "名前をいれてね！";
        return;
    }
    // Rust の関数を呼び出す
    result.innerText = hello(name);
});
