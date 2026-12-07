## はじめに

この教材では、`Rust` で書いた関数を `WebAssembly` に変換し、ブラウザの `JavaScript` から呼び出すところまでを学びます。

| 区分 | 内容 |
| ---- | ---- |
| Rust とは | 特徴、使われる分野、他の言語との比較 |
| 環境構築 | Rust、Node.js、wasm-pack の導入 |
| エディタの準備 | VS Code の拡張機能 |

---

## 学習のゴール

この教材では、次の内容を達成します。

- `Rust` と `WebAssembly` が何かを説明できる
- `Rust` で簡単な関数を作り、`WebAssembly` にコンパイルできる
- ブラウザ（`JavaScript`）から、`Rust` で作った関数を呼び出せる
- `WebAssembly` モジュールの仕組みと、`JavaScript` との連携の基本を理解する

### 前提条件

| ツール | バージョンの目安 | 備考 |
| ---- | ---- | ---- |
| Rust | 1.80 以上 | rustup でインストール |
| Node.js | 20 以上 | npm 付き |
| wasm-pack | 0.12 以上 | Rust 用の WebAssembly ビルドツール |

> `HTML` と `JavaScript` の基本的な知識があると、スムーズに進められます。`Rust` の知識は不要です。

## Rustとは

### Rustの特徴

`Rust` は、**高速・安全・並行処理に強い**システムプログラミング言語です。`C` や `C++` のような性能を持ちながら、**コンパイル時にメモリの安全性を保証**します。

| 特徴 | 内容 |
| ---- | ---- |
| 高速 | C、C++ と同等の実行速度 |
| 安全 | ガベージコレクションなしで、メモリ管理のミスを防止 |
| 並行処理 | スレッドや非同期処理を、安全に実装できる |
| クロスプラットフォーム | Mac、Windows、Linux などに対応 |
| WebAssembly 対応 | ブラウザで動く WebAssembly を、標準の機能で生成 |

### Rustが使われる分野

`Rust` は多くの分野で使われており、AWS、Microsoft、Google、Mozilla などの大企業も採用しています。

| 分野 | 具体例 |
| ---- | ---- |
| Web 開発 | バックエンドサーバー（Actix Web、Axum） |
| WebAssembly | ブラウザ上の高速処理（ゲーム、画像処理） |
| システム開発 | OS のカーネル（Linux に採用）、デバイスドライバ |
| ブロックチェーン | Solana、Polkadot |
| CLI ツール | GitHub CLI、ripgrep |
| ゲーム開発 | Bevy エンジン |

### 他の言語との比較

| 項目 | Rust | C / C++ | Python |
| ---- | ---- | ---- | ---- |
| 実行速度 | 速い | 速い | 遅め |
| メモリ安全 | コンパイル時に保証 | 手動で管理 | GC が管理 |
| 学習の難しさ | 高い（所有権の概念） | 高い | 低い |
| 並行処理 | 安全で強力 | バグを起こしやすい | GIL の制約あり |
| WebAssembly | 標準でサポート | Emscripten 経由 | Pyodide など別の仕組み |

> `Rust` は、学習の難しさが最大の壁です。特に**所有権**は、はじめは戸惑いますが、コンパイラがエラーの原因と直し方を詳しく教えてくれます。

## 環境構築

### 必要なもの

| ツール | 役割 |
| ---- | ---- |
| rustup | Rust のインストールとバージョン管理 |
| rustc | Rust のコンパイラ |
| cargo | プロジェクトの作成、ビルド、実行、パッケージ管理 |
| wasm-pack | WebAssembly のビルドと、JavaScript 用ファイルの生成 |
| Node.js | ビルドコマンドと、ローカルサーバーの実行 |

> `rustup` を入れると、`rustc` と `cargo` もまとめて導入されます。普段は `rustc` を直接使わず、`cargo` を通して操作します。

### Node.jsのインストール

`Node.js` は、公式サイト（https://nodejs.org/ja/）からインストールするか、`macOS` では `Homebrew` で導入します。

```bash
brew install node
```

インストールが完了したら、バージョンを確認します。

```bash
node -v
```

```txt
v22.14.0
```

### Rustのインストール

`macOS` と `Linux` では、ターミナルで次のコマンドを実行します。

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

`macOS` で `Homebrew` を使う場合は、`rustup` を入れてから初期化します。

```bash
brew install rustup
rustup-init
```

`Windows` では、公式サイト（https://rustup.rs）からインストーラーを入手して実行します。

インストール中の設問では、そのまま `Enter` を押して、標準のインストールを選びます。

```txt
1) Proceed with standard installation (default - just press enter)
2) Customize installation
3) Cancel installation
```

### パスの設定

`cargo` のコマンドが使えるように、`~/.zshrc` にパスを追加します（`rustup` の標準インストールでは、自動で追加される場合があります）。

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

設定を再読み込みします。

```bash
source ~/.zshrc
```

### wasm-packのインストール

`WebAssembly` 用の設定と、ビルドツール `wasm-pack` を追加します。

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

### バージョンの確認

**ターミナルを開き直して**から、それぞれのバージョンを確認します。

```bash
rustc --version
cargo --version
wasm-pack --version
node --version
```

```txt
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
wasm-pack 0.13.1
v22.14.0
```

> バージョンの数字は、環境によって異なります。それぞれ表示されれば問題ありません。

### 更新

```bash
rustup update
```

## エディタの準備

`VS Code` を使う場合は、次の拡張機能を追加します。

| 拡張機能 | 役割 |
| ---- | ---- |
| rust-analyzer | 構文解析、コードの補完、エラー表示、ビルドの補助 |
| CodeLLDB | VS Code 上でデバッグを実行 |

### rust-analyzer

`rust-analyzer` を入れると、コードを書くだけで**自動でエラーを確認**できます。

<img src="/storage/teaching_material/vscode_ex_rust_analyzer.png" width="600">

### CodeLLDB

`LLDB` は macOS の標準デバッガです。`CodeLLDB` は、`VS Code` で `LLDB` を扱うための拡張機能で、`F5` キーによるデバッグ実行に使います。

<img src="/storage/teaching_material/vscode_ex_code_lldb.png" width="600">

> `JetBrains` の IDE を使う場合は、`RustRover` を利用します。

## まとめ

| 項目 | 内容 |
| ---- | ---- |
| Rust | 高速、安全、並行処理に強い言語 |
| 所有権 | Rust の最大の特徴であり、学習の壁 |
| rustup | Rust をまとめて導入するツール |
| cargo | 作成、ビルド、実行を行う基本ツール |
| wasm-pack | Rust を WebAssembly に変換するツール |
| rust-analyzer | コード補完とエラー表示の拡張機能 |
