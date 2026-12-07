import init, {
    hello,
    add, 
    contrast_ratio, 
    wcag_level, 
    palette, 
    gradient
} from "../pkg/rust_samples.js";

// 初期化（WASMのロード）
await init();

// ---- あいさつ ----
const nameInput = document.getElementById('user-name');
const helloBtn = document.getElementById('helloBtn');
const resultHello = document.getElementById('result-hello');

helloBtn.addEventListener('click', () => {
    const name = nameInput.value;
    if (!name) {
        resultHello.innerText = "名前をいれてね！";
        return;
    }
    resultHello.innerText = hello(name);
});

// ---- 足し算 ----
const num1Input = document.getElementById('number-1');
const num2Input = document.getElementById('number-2');
const calculateBtn = document.getElementById('calculateBtn');
const resultAdd = document.getElementById('result-add');

calculateBtn.addEventListener('click', () => {
    const num1 = parseInt(num1Input.value) || 0;
    const num2 = parseInt(num2Input.value) || 0;
    resultAdd.innerText = add(num1, num2);
});

// ---- コントラスト比チェッカー ----
const fgInput = document.getElementById('fg-color');
const bgInput = document.getElementById('bg-color');
const preview = document.getElementById('contrast-preview');
const contrastResult = document.getElementById('contrast-result');

function updateContrast() {
    preview.style.color = fgInput.value;
    preview.style.backgroundColor = bgInput.value;
    try {
        const ratio = contrast_ratio(fgInput.value, bgInput.value);
        contrastResult.innerText = `${ratio.toFixed(2)} : 1（${wcag_level(ratio)}）`;
    } catch (e) {
        // Rust の Err は JS の例外として届く
        contrastResult.innerText = e;
    }
}

fgInput.addEventListener('input', updateContrast);
bgInput.addEventListener('input', updateContrast);
updateContrast();

// ---- 配色ジェネレーター ----
const baseInput = document.getElementById('base-color');
const schemeSelect = document.getElementById('scheme');
const paletteResult = document.getElementById('palette-result');
const paletteMessage = document.getElementById('palette-message');

function updatePalette() {
    paletteResult.innerHTML = '';
    try {
        const colors = palette(baseInput.value, schemeSelect.value);
        colors.forEach((color) => {
            const swatch = document.createElement('button');
            swatch.style.backgroundColor = color;
            // 文字色は、白と黒のうちコントラスト比が高い方を Rust で判定する
            swatch.style.color = contrast_ratio('#ffffff', color) >= contrast_ratio('#000000', color)
                ? '#ffffff' : '#000000';
            swatch.className = 'flex-1 flex items-end justify-center pb-3 font-mono text-xs';
            swatch.textContent = color;
            swatch.addEventListener('click', async () => {
                await navigator.clipboard.writeText(color);
                paletteMessage.innerText = `${color} をコピーしました`;
            });
            paletteResult.appendChild(swatch);
        });
        paletteMessage.innerText = '';
    } catch (e) {
        paletteMessage.innerText = e;
    }
}

baseInput.addEventListener('input', updatePalette);
schemeSelect.addEventListener('change', updatePalette);
updatePalette();

// ---- グラデーション作成 ----
const gradFrom = document.getElementById('grad-from');
const gradTo = document.getElementById('grad-to');
const gradSteps = document.getElementById('grad-steps');
const gradSrgb = document.getElementById('grad-srgb');
const gradLinear = document.getElementById('grad-linear');
const gradCss = document.getElementById('grad-css');
const gradMessage = document.getElementById('grad-message');

function updateGradient() {
    try {
        const steps = parseInt(gradSteps.value) || 0;
        const srgb = gradient(gradFrom.value, gradTo.value, steps, 'srgb');
        const linear = gradient(gradFrom.value, gradTo.value, steps, 'linear');
        const toCss = (colors) => `linear-gradient(90deg, ${colors.join(', ')})`;

        gradSrgb.style.background = toCss(srgb);
        gradLinear.style.background = toCss(linear);
        gradCss.innerText = `background: ${toCss(linear)};`;
        gradMessage.innerText = '';
    } catch (e) {
        gradMessage.innerText = e;
    }
}

gradFrom.addEventListener('input', updateGradient);
gradTo.addEventListener('input', updateGradient);
gradSteps.addEventListener('input', updateGradient);
updateGradient();
