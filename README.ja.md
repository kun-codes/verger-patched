<div align="center">

<img src="docs/logo.png" width="96" alt="">

# Verger

Windows 版 Apple Music を、Wine を使って Linux で。

[English](README.md) | [Français](README.fr.md) | **日本語**

[![ライセンス: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-1689C6)](LICENSE)

</div>

> 非公式プロジェクトで、Apple・Microsoft とは関係ありません。両社のコードは含まれていません。アプリ本体はご自身で用意していただき、それ以外はセットアップスクリプトが公式の配布元から取得します。

## できること・できないこと

サインインからライブラリ、非公開プレイリスト、検索、ラジオ、曲の再生（ロスレス ALAC を含む）まで使えます。歌詞、再生キュー、右クリックメニュー、ダブルクリックでの再生、アーティストやアルバムへのリンク、カルーセルの矢印ボタン、プレイリストや再生キューへのドラッグ＆ドロップ、シーク、なめらかなスクロール、ミニプレーヤー、メディアキーとデスクトップのメディア操作（MPRIS、python-gobject が必要）、音量、設定画面、ウィンドウのサイズ変更、マウスホイールも動き、日本語などの曲名も正しく表示されます。

まだ動かないのは、アニメーションするアートワーク、ミニプレーヤーからメインウィンドウに戻るボタン（タスクバーでメインウィンドウをクリックしてください）、トラック部分から始めるプログレスバーのドラッグです（クリックするかつまみをつかんでください。速いドラッグでオーディオエージェントが落ちることがあり、その場合はアプリを再起動します）。

## インストール

### 1. アプリを入手する

必要なのは Microsoft Store 版 Apple Music のパッケージ、バージョン **1.1792.39941.0**（製品 ID `9PFHDD62MXS1`）です。Windows なら Store がダウンロードしてくれます。Linux からは、store.rg-adguard.net などのサイトに製品 ID を入れると、Microsoft のサーバーへの直接リンクが表示されます。`AppleInc.AppleMusicWin_1.1792.39941.0_neutral_~_nzyj5cx40ttqa.msixbundle` のような名前のファイルを選んでください。

ほかのバージョンでも起動はしますが、メモリ上のパッチが適用されないため、マウスホイールや再生中の終了がうまく動かない可能性があります。

### 2. スクリプトを実行する

```sh
git clone https://github.com/AnnoyedDev/verger
cd verger
./setup.sh ~/ダウンロード/AppleInc.AppleMusicWin_1.1792.39941.0_neutral_~_nzyj5cx40ttqa.msixbundle
```

スクリプトはすべてを一度に行います。終わった手順は飛ばすので、何度実行しても大丈夫です。中身は次のとおりです。

1. ディストリビューションのパッケージマネージャーでビルドツールとライブラリを入れる（`sudo` を求められます）
2. Wine 11.18 staging-tkg（[Kron4ek](https://github.com/Kron4ek/Wine-Builds) 版、チェックサム固定）を `wine/` にダウンロードする
3. アプリを `app/` に展開する
4. [`stubs/redist/README.ja.md`](stubs/redist/README.ja.md) で説明している Microsoft のコンポーネント 3 種類を取得する
5. Wine プレフィックスを作り、シムをビルドし、WebView2 を入れる
6. [Apple の利用規約](https://www.apple.com/legal/internet-services/itunes/)を案内する（初回起動時にアプリが同意を求めます。`--accept-eula` を付けると代わりに同意を記録します）

ディスクの空きは 2 GB ほど必要です。

### ディストリビューション別

**Arch Linux 系**：準備は不要です。スクリプトが依存関係だけの `verger` メタパッケージ（`packaging/arch/PKGBUILD`）を作り、`makepkg` と `pacman` で入れます。`rust` パッケージが入っている場合は、`rustup` への置き換えを承認してください。

**Debian・Ubuntu 系**：こちらも準備は不要です。スクリプトが `verger` メタパッケージ（`packaging/debian/`）を作り、`apt` で入れます。`rustup` パッケージがないリリースでは、rustup.rs から入れます。

**NixOS**：`setup.sh`、`env.sh`、`apple-music.sh` は `shell.nix` の FHS 環境に自動で入ります。`configuration.nix` に次を追加して `sudo nixos-rebuild switch` を実行してください。

```nix
boot.kernelModules = [ "ntsync" ];
services.udev.extraRules = ''KERNEL=="ntsync", MODE="0666"'';
services.pipewire = { enable = true; pulse.enable = true; };
hardware.graphics.enable = true;
fonts.packages = with pkgs; [ noto-fonts noto-fonts-cjk-sans ];
```

**その他のディストリビューション**：`rustup`、x86_64 向け MinGW-w64 クロスコンパイラ（gcc・binutils・winpthreads）、fontTools 入りの Python 3、`unzip`、`7z`、`cabextract`、`curl`、`xz`、`pactl`、Noto フォント、Wine が使うライブラリ（freetype、fontconfig、gnutls、Vulkan ローダー、Wayland、xkbcommon、PulseAudio、ALSA、Mesa）に相当するものを入れてから、`./setup.sh --no-deps <msixbundle>` を実行します。

## 使い方

```sh
./apple-music.sh            # 起動
./env.sh wineserver -k      # 終了（固まったときもこれで復帰）
```

ログは `logs/` に残ります。アカウント関連の情報が入っているので、人に渡す前に中身を確認してください。`./record-audio.sh` を使うと再生中の音を FLAC で `recordings/` に録音でき、Spek などで音質を確かめられます。

アンインストールはフォルダーを消すだけです。Apple のセッションも含め、すべてその中にあります。

## 困ったときは

| 症状 | 対処 |
| --- | --- |
| ウィンドウが固まった | `./env.sh wineserver -k` のあと、もう一度起動 |
| 音が出ない | PipeWire か PulseAudio が動いているか確認（`pactl info`） |
| アジア圏の曲名が四角になる | Noto CJK フォントを入れる |
| `setup.sh` がチェックサムエラーで止まる | `.setup-downloads/` を消して再実行 |

`err:combase:RoGetActivationFactory Failed to find library` や `Wayland compositor doesn't support` といった行は、Wine がいつも出すもので問題ありません。

## 仕組み

アプリが必要とする WinRT・WinUI 3・DirectComposition の一部が Wine にはありません。その穴を Rust 製の `stubs/amshim` が埋めます。Wine で正しく動かないインポートは `stubs/pkgshim.c` が差し替え（一覧は `stubs/missing.h`）、アプリが開くだけで使わない WinRT クラスは `stubs/gen.py` が空の実装として生成します。メモリ上のパッチはバージョン 1.1792.39941.0 の DLL 専用で、書き込む前にバイト列を確かめます。

開発者向け：`stubs/build.sh` でシムを再ビルド・再インストール、`cd stubs/amshim && cargo test --lib --target x86_64-unknown-linux-gnu` でテスト、`AMSHIM_TRACE=1` で詳しいトレースを出せます。

## ライセンス

[PolyForm Noncommercial 1.0.0](LICENSE)。営利目的でなければ、使うのも改変するのも配布するのも自由です。Apple Music と Apple は Apple Inc. の商標、Windows と WinUI は Microsoft の商標です。
