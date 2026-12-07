## WebAssembly

この章では、`Rust` で書いた関数を `WebAssembly` に変換し、**ブラウザの `JavaScript` から呼び出して画面に表示する**ところまでを体験します。

| 区分 | 内容 |
| ---- | ---- |
| WebAssembly とは | 仕組み、動く場所、JavaScript との役割分担 |
| 関数の公開 | wasm-bindgen、Cargo.toml の設定、テスト |
| ビルド | wasm-pack と、生成されるファイル |
| ブラウザで表示 | HTML と JavaScript から呼び出し、動作確認 |

---

## WebAssemblyとは

### WebAssemblyの概要

`WebAssembly`（`Wasm`）は、**ブラウザで高速に動作するバイナリ形式のプログラム**です。

`Rust` や `C++` などで書いたコードを `.wasm` ファイルに変換し、`JavaScript` から呼び出して利用できます。

### Wasmはどこで動くのか

`Wasm` は、**ランタイム（実行環境）の上で動くバイナリ形式のプログラム**です。`cargo run` で動く実行ファイルとは違い、単独では動きません。

| 項目 | 内容 |
| ---- | ---- |
| 実行形式 | .wasm（バイナリ） |
| 単独での実行 | 不可（ランタイムが必要） |
| 主な動作環境 | ブラウザ、Node.js、wasmtime などのランタイム |
| 外部とのやり取り | ホストが提供する関数だけ（安全な隔離） |

この教材のサンプルは、**ブラウザの中だけで動きます**。サーバー側の処理（バックエンド）はありません。

| 場面 | 使うもの | 役割 |
| ---- | ---- | ---- |
| ビルド時 | cargo、wasm-pack（CLI） | Rust を wasm に変換 |
| 配信時 | http-server | ファイルを渡すだけ |
| 実行時 | ブラウザ | wasm を読み込み、JavaScript から呼ぶ |

> `CLI` が出てくるのは**ビルドする側**です。できあがった `wasm` は、ブラウザが実行します。

`WASI` という規格を使うと、ブラウザなしで `CLI` として `Wasm` を動かすこともできます。ただし、これは別の使い方です。この教材の `#[wasm_bindgen]` は、ブラウザの `JavaScript` から呼ぶ用途です。

### JavaScriptとの関係

`Wasm` は `JavaScript` の置き換えではなく、**役割を分担して使います**。

| 役割 | 担当 |
| ---- | ---- |
| 画面操作（DOM） | JavaScript |
| イベント処理 | JavaScript |
| 計算・重い処理 | Rust（Wasm） |
| 型安全なロジック | Rust（Wasm） |

> この教材のサンプルでは、画面操作を `JavaScript`、計算と文字列生成を `Rust` が担当しています。


### 全体の流れ

`Rust` のコードをビルドして `Wasm` と `JavaScript` の連携ファイルを生成し、ブラウザから読み込みます。

<img src="/storage/teaching_material/wasm_build_flow.svg" width="600">


## 開発の準備

### 必要なツール

| ツール | 用途 |
| ---- | ---- |
| rustup / cargo | Rust の導入とビルド |
| wasm-pack | Wasm のビルドと、pkg の生成 |
| wasm-bindgen | Rust と JavaScript の橋渡し |
| ローカルサーバー | public の配信 |

導入は、「はじめに」の章で済んでいます。まだの場合は、次のコマンドを実行します。

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

> `wasm32-unknown-unknown` は、ブラウザ向け `Wasm` を出力するためのターゲットです。

### cargoとwasm-pack

| 項目 | cargo | wasm-pack |
| ---- | ---- | ---- |
| 主な役割 | Rust 標準のビルドとパッケージ管理 | Rust を WebAssembly に変換し、JS 連携を簡単にする |
| 導入 | Rust と一緒に導入される | 別途 cargo install が必要 |
| プロジェクト作成 | cargo new | 行わない（cargo で作る） |
| 依存管理 | crates.io から取得 | cargo を内部で利用 |
| JS 連携 | できない | 連携ファイルを自動で生成 |

### wasm-packのコマンド

| コマンド | 内容 |
| ---- | ---- |
| wasm-pack build | Wasm と JS の連携ファイルを生成 |
| wasm-pack build --target web | ブラウザ向けに生成 |
| wasm-pack build --target nodejs | Node.js 向けに生成 |
| wasm-pack test --node | Node.js でテストを実行 |
| wasm-pack publish | npm にパッケージを公開 |

### wasm-bindgenとは

`wasm-bindgen` は、**`Rust` の関数を `JavaScript` から呼び出せるようにするライブラリ**です。

`Wasm` は数値のやり取りしか直接できません。`wasm-bindgen` が、文字列などの変換と `JavaScript` 側の連携コードを自動で生成します。

## Rustの関数を公開する

### 作るもの

「Rustをはじめる」の章で作った `hello` プロジェクトを、`WebAssembly` に対応させます。名前を受け取り、あいさつを返す関数を作ります。

<img src="/storage/teaching_material/hello_wasm_flow.svg" width="600">

1. Rust で関数を書く
2. ビルドして WebAssembly に変換する
3. JavaScript から読み込む
4. HTML の画面に表示する

### Cargo.tomlを設定する

`WebAssembly` として公開するために、`Cargo.toml` を次のように書き換えます。

```toml
[package]
name = "hello"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
wasm-bindgen = "0.2.104"
```

| 設定 | 内容 |
| ---- | ---- |
| cdylib | WebAssembly として出力するための形式 |
| rlib | Rust 内（テスト等）から利用する形式 |
| wasm-bindgen | Rust と JavaScript をつなぐライブラリ |

### Rustのコードを書く

`src/lib.rs` を新しく作り、ブラウザから呼び出す関数を書きます。

```rust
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
```

| 要素 | 内容 |
| ---- | ---- |
| use wasm_bindgen::prelude::* | wasm-bindgen の機能を読み込む |
| #[wasm_bindgen] | JavaScript へ公開する指定 |
| pub fn hello | 外から呼べる関数 |
| name: &str | 文字列を受け取る引数 |
| -> String | 文字列を返す指定 |
| format! | 値を埋め込んだ文字列を作るマクロ |

> 関数の最後の式（`;` なし）が、戻り値になります。

テストは、ビルドの前に動作を確認するためのものです。

```bash
cargo test
```

```txt
test tests::test_hello ... ok
```


### 文字列の受け渡し

`hello` は `&str` を受け取り、`String` を返します。変換は `wasm-bindgen` が行います。

<img src="/storage/teaching_material/bindgen_string.svg" width="600">

JavaScript から見ると、通常の文字列として扱えます。

### 型の対応

| Rust | JavaScript |
| ---- | ---- |
| i32、u32、f64 | number |
| bool | boolean |
| &str、String | string |


## ビルドする

`package.json` を作り、ビルドと起動のコマンドを登録します。

```json
{
  "name": "hello",
  "version": "1.0.0",
  "scripts": {
    "build": "wasm-pack build --target web --out-dir ./public/pkg",
    "start": "npx http-server public -p 8080 -c-1"
  }
}
```

```bash
npm run build
```

`public/pkg` に、ブラウザ用のファイルが生成されます。

```txt
public/pkg/
├── hello.js
├── hello_bg.wasm
├── hello.d.ts
├── hello_bg.wasm.d.ts
└── package.json
```

| ファイル | 内容 |
| ---- | ---- |
| hello_bg.wasm | Rust をコンパイルしたバイナリ |
| hello.js | wasm を読み込み、関数を呼ぶ連携コード |
| hello.d.ts | TypeScript 用の型定義 |

> ファイル名の `hello` は、`Cargo.toml` の `name` から付きます。`pkg` は自動生成されるため、直接編集しません。

## ブラウザで表示する

### HTMLとJavaScript

`public/index.html` に、入力欄、ボタン、結果の表示場所を作ります。

```html
<input id="user-name" type="text" placeholder="Your Name">
<button id="helloBtn">HELLO</button>
<p id="result"></p>

<script type="module" src="js/app.js"></script>
```

`public/js/app.js` で、`Rust` の関数を読み込んで呼び出します。

```javascript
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
```

| 要素 | 内容 |
| ---- | ---- |
| import init, { hello } | 連携コードから、初期化関数と Rust の関数を読み込む |
| await init() | wasm の読み込みを待つ |
| hello(name) | Rust の関数を、通常の関数のように呼ぶ |
| innerText | 画面に文字を表示する |

**`init()` が完了する前に、`Rust` の関数は呼べません。**

呼び出しの流れは次のとおりです。

<img src="/storage/teaching_material/wasm_js_call.svg" width="600">

### ブラウザで確認する

`ES Module` と `.wasm` はファイルを直接開くと動作しないため、**ローカルサーバー**で配信します。

```bash
npm start
```

ブラウザで `http://localhost:8080` を開き、名前を入力して `HELLO` を押します。

| 操作 | 期待する結果 |
| ---- | ---- |
| 名前に Rust と入力して HELLO | Hello, Rust! |
| 名前が空で HELLO | 名前をいれてね！ |

> 画面のレイアウトには `Tailwind CSS` を使っています。`wasm` のサンプルと同じ見た目です。


## つまずいたときは

### よくあるエラー

| 症状 | 原因と対処 |
| ---- | ---- |
| command not found: wasm-pack | cargo install wasm-pack を実行していない |
| pkg が見つからない | npm run build を実行していない |
| wasm の読み込み失敗 | ローカルサーバー経由で開く（file:// では動かない） |
| 関数が見つからない | #[wasm_bindgen] と pub の付け忘れ |
| 画面が変わらない | 再ビルドして、ブラウザを再読み込み（キャッシュを無効に） |
| address already in use | 8080 番を別のサーバーが使用中。-p の番号を変更 |

### 開発の流れ

1. lib.rs に関数を追加し、#[wasm_bindgen] を付ける
2. cargo test でテストする
3. npm run build で pkg を生成する
4. app.js から関数を呼び出す
5. ブラウザで確認する

> `file://` で開くと、`CORS` や `MIME` タイプの制限でエラーになります。

## まとめ

| 項目 | 内容 |
| ---- | ---- |
| WebAssembly | ブラウザで動くバイナリ形式 |
| 実行場所 | ランタイム上（この教材ではブラウザ） |
| バックエンド | 不要（ビルドだけ CLI を使う） |
| 役割分担 | 画面は JS、計算は Rust |
| wasm-bindgen | Rust 関数を JS から呼べるようにする |
| crate-type | cdylib と rlib を指定 |
| #[wasm_bindgen] | 公開する関数に付与 |
| wasm-pack | ビルドと pkg 生成 |
| await init() | wasm の読み込みを待つ |
| npm start | ローカルサーバーで確認 |
| cargo test | Wasm 化せずにテスト |
