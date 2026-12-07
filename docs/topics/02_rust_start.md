## Rustをはじめる

この章では、`cargo` でプロジェクトを作り、`Hello World` を実行し、`Rust` の基本文法を学びます。

| 区分 | 内容 |
| ---- | ---- |
| cargo | プロジェクトの作成、ビルド、実行を行うツール |
| Hello World | 最小のプログラムを実行 |
| 基本文法 | 変数、型、条件分岐、繰り返し、所有権、借用 |

---

## cargoとは

### cargoの役割

`cargo` は、**Rust 公式のビルドとパッケージ管理のツール**です。`Rust` をインストールすると、自動で導入されます。`Python` の `pip` と `venv`、`Node.js` の `npm` にあたります。

| 機能 | 内容 |
| ---- | ---- |
| プロジェクト作成 | 新しいプロジェクトの雛形を自動で生成 |
| ビルド | コードをコンパイルして実行ファイルを生成 |
| 実行 | プログラムを直接実行 |
| 依存管理 | 外部ライブラリ（クレート）を自動でダウンロードして管理 |
| テスト | テストコードを実行 |
| 公開 | 自作のライブラリを crates.io へ公開 |

### 基本コマンド

| コマンド | 用途 |
| ---- | ---- |
| cargo new 名前 | 新しいプロジェクトを作る |
| cargo build | ビルドだけ行う |
| cargo run | ビルドして実行する |
| cargo check | 実行ファイルを作らず、エラーだけ確認する（高速） |
| cargo test | テストを実行する |
| cargo update | 依存ライブラリを更新する |
| cargo build --release | 最適化してビルドする（実行速度が速い） |

## プロジェクトを作る

### cargo new

`cargo new` で、`hello` という名前のプロジェクトを作ります。

```bash
cargo new hello
cd hello
```

```txt
hello/
├── Cargo.toml
├── .gitignore
└── src/
    └── main.rs
```

| ファイル | 役割 |
| ---- | ---- |
| Cargo.toml | プロジェクトの名前、バージョン、依存パッケージの設定 |
| src/ | ソースコードの置き場所 |
| src/main.rs | 実行用プログラムの開始位置（main 関数がある） |
| .gitignore | git で管理しないファイルの指定 |

> プロジェクトは、**IDE でプロジェクトのフォルダを直接開いて**作業します。`VS Code` なら `code hello` で開けます。親のフォルダを開くと、`rust-analyzer` が認識しないことがあります。

### Cargo.toml

```toml
[package]
name = "hello"
version = "0.1.0"
edition = "2024"

[dependencies]
```

| 項目 | 内容 |
| ---- | ---- |
| name | プロジェクト名 |
| version | バージョン |
| edition | Rust の文法のバージョン（2024 が最新の世代） |
| dependencies | 使う外部パッケージを書く場所（今は空） |

## Hello World

### main関数

`src/main.rs` には、最初から次のコードが書かれています。

```rust
fn main() {
    println!("Hello, world!");
}
```

| 要素 | 内容 |
| ---- | ---- |
| fn main | プログラムが最初に実行する関数 |
| println! | 文字列を表示して改行するマクロ |
| ! | マクロであることを示す印 |
| ; | 文の終わり |

### 実行する

```bash
cargo run
```

```txt
   Compiling hello v0.1.0 (/path/to/hello)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.25s
     Running `target/debug/hello`
Hello, world!
```

`cargo run` は、**ビルドと実行を続けて行います**。2回目以降は、ソースを変更していなければコンパイルを省略します。

`VS Code` では、`F5` キー（または「実行とデバッグ」）でも実行できます。初回は `launch.json` の作成を求められるので、案内に従って作成します。

### ビルドの出力先

ビルドすると、`target` フォルダが作られます。

```txt
target/
├── debug/
│   └── hello
└── release/
    └── hello
```

| フォルダ | 内容 |
| ---- | ---- |
| debug | cargo build、cargo run の出力（開発用） |
| release | --release の出力（配布用で高速） |

> `target` は自動で生成され、容量も大きくなります。`.gitignore` で管理対象から外されているため、そのままで問題ありません。`rust-analyzer` を有効にしていると、コードを書くだけで `cargo check` が実行されます。

### メッセージを変えてみる

`main.rs` を書き換えて、もう一度 `cargo run` を実行します。

```rust
fn main() {
    let name = "Rust";
    println!("Hello, {}!", name);
}
```

```txt
Hello, Rust!
```

`{}` の位置に、後ろで指定した値が入ります。

### よくあるエラー

| 症状 | 原因と対処 |
| ---- | ---- |
| command not found: cargo | ターミナルを開き直す。それでも出る場合は PATH を確認 |
| could not find Cargo.toml | プロジェクトのフォルダに移動していない |
| expected ; | 文の終わりの ; が抜けている |
| cannot find macro | println! の ! を付け忘れている |

エラーメッセージは、`Rust` では**原因と修正のヒントが詳しく表示されます**。まずは、表示された内容を落ち着いて読みます。

## 基本文法

ここからは、`Rust` の基本文法を学びます。サンプルのコードは、`wasm/src/main.rs` にまとめてあります。各関数を `main` から呼び出して、`cargo run` で結果を確認します。

```rust
fn main() {
    show_types();
    // 以降、学んだ関数を追加していく
}
```

### 変数と可変性

`Rust` の変数は、**標準では変更できません**（不変）。変更したい場合は `mut` を付けます。

```rust
fn calculate() {
    let x = 5;        // 不変
    let mut y = 10;   // 可変

    println!("x = {}, y = {}", x, y);

    y = 20;           // OK
    println!("更新後: y = {}", y);
}
```

| 宣言 | 再代入 |
| ---- | ---- |
| let x = 5 | 不可 |
| let mut y = 10 | 可能 |

> `{}` は変数の値を埋め込む場所です。

### データ型

```rust
fn show_types() {
    let a: i32 = 42;                       // 整数
    let b: f64 = 3.14;                     // 浮動小数点
    let c: bool = true;                    // 真偽値
    let d: char = 'A';                     // 文字
    let s1: &str = "Rust";                 // 文字列スライス
    let mut s2 = String::from("Hello, ");  // 可変なString
    s2.push_str("Tokyo!");                 // 文字列を追加
}
```

| 型 | 内容 |
| ---- | ---- |
| i32 | 32ビットの符号付き整数 |
| f64 | 64ビットの浮動小数点数 |
| bool | true または false |
| char | 1文字（シングルクォート） |
| &str | 文字列スライス（読み取り専用） |
| String | 変更できる文字列 |

### 条件分岐

```rust
fn show_score() {
    let score = 85;

    if score >= 90 {
        println!("Excellent!");
    } else if score >= 70 {
        println!("Good!");
    } else {
        println!("Keep trying!");
    }
}
```

条件式に `()` は不要です。`score` は 85 なので、`Good!` が表示されます。

### 繰り返し

```rust
fn show_counts() {
    for i in 1..=5 {
        println!("i = {}", i);
    }

    let mut count = 0;
    while count < 3 {
        println!("count = {}", count);
        count += 1;
    }
}
```

| 構文 | 内容 |
| ---- | ---- |
| 1..=5 | 1 から 5 まで（5 を含む） |
| 1..5 | 1 から 4 まで（5 を含まない） |
| for | 範囲やコレクションを順に処理 |
| while | 条件が真の間、繰り返し |

### 所有権

`Rust` の最大の特徴が**所有権**です。値には必ず1つの持ち主（所有者）がいます。

```rust
fn show_ownership() {
    let s1 = String::from("Rust");
    let s2 = s1;  // 所有権が s2 に移動（ムーブ）

    // println!("{}", s1);  // エラー：s1 は使えない
    println!("{}", s2);     // OK
}
```

<img src="/storage/teaching_material/ownership_move.svg" width="600">

### 借用

所有権を渡さずに値を使うには、**参照（`&`）で借用**します。

```rust
fn main() {
    let s = String::from("Hello");
    show_length(&s);    // 所有権は移動しない
    println!("{}", s);  // s はまだ使える
}

fn show_length(text: &String) {
    println!("文字列の長さ: {}", text.len());
}
```

| 渡し方 | 呼び出し後の元の変数 |
| ---- | ---- |
| show_length(s) | 使えない（ムーブ） |
| show_length(&s) | 使える（借用） |

> 所有権の仕組みにより、メモリの解放忘れや二重解放を、コンパイル時に防げます。


## まとめ

| 項目 | 内容 |
| ---- | ---- |
| cargo | 作成、ビルド、実行を行う基本ツール |
| cargo new | プロジェクトを作る |
| main.rs | main 関数から実行が始まる |
| println! | 文字列を表示するマクロ |
| cargo run | ビルドして実行 |
| cargo check | エラーだけ素早く確認 |
| 変数 | 標準は不変、mut で可変 |
| 型 | i32、f64、bool、char、&str、String |
| 条件分岐 | if、else if、else |
| 繰り返し | for、while |
| 所有権 | 代入で持ち主が移動 |
| 借用 | & で所有権を渡さず利用 |
