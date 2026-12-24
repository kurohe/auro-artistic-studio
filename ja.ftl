### language: ja

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = デコード、JPEG再構成
codec-lossless-encode = 可逆エンコード
codec-decode-encode = デコード、エンコード
codec-decode = デコード
codec-16-bit-pcm-encode = 16ビットPCMエンコード
codec-hex-and-byte-map = 16進数とバイトマップ
codec-anything-else = その他
codec-built-in = 組み込み

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos（最もシャープ）
filter-bicubic = バイキュービック
filter-bilinear = バイリニア（ソフト）
filter-nearest = ニアレストネイバー（ピクセルアート）
the-picture-has-no-pixels = 画像にピクセルがありません
float-pictures-are-not-converted-yet = 浮動小数点画像の変換にはまだ対応していません
jpeg-xl-writing-not-build = このビルドではJPEG XLの書き出しに対応していません

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = Clip Studio Paintのサブツールではありません
the-file-holds-no-sub-tool = ファイルにサブツールが含まれていません
a-picture-the-brush-uses-is-missing = ブラシが使用する画像が見つかりません
the-file-holds-no-brushes = ファイルにブラシが含まれていません
edit-brushes = ブラシを編集
brushes-library = ブラシ
custom-brushes = カスタム

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = ペン
brush-group-marker = マーカー
brush-group-pencil = 鉛筆
brush-group-pastel = パステル
brush-group-watercolor = 水彩
brush-group-thick-paint = 厚塗り
brush-group-ink = インク
brush-group-airbrush = エアブラシ
brush-group-effect = 効果
brush-group-flower = 花
brush-group-clothing = 服
brush-group-lines = 線
brush-group-eraser = 消しゴム
trimming-left-no-sound = トリミングしても音声は残りません

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = PNG画像
jpeg-xl-picture = JPEG XL画像
jpeg-picture = JPEG画像
webp-picture = WebP画像
tiff-picture = TIFF画像
bmp-picture = BMP画像
tga-picture = TGA画像
gif-picture = GIF画像
qoi-picture = QOI画像
ico-picture = ICO画像
ppm-picture = PPM画像
wav-sound = WAV音声
flac-sound = FLAC音声
aiff-sound = AIFF音声
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4（H.264）
movie-format-avi-mjpeg = AVI（Motion JPEG）
movie-quality-small = ファイルサイズ小
movie-quality-normal = 標準
movie-quality-high = 高画質
movie-padded-note = MP4では幅と高さを偶数にする必要があるため、1ピクセル追加されます
movie-no-encoder = このシステムにはMP4（H.264）エンコーダーがありません
movie-no-sound-track = この動画形式には音声が含まれません
movie-wrong-size = すべてのフレームを動画と同じサイズにする必要があります
movie-bad-size = 動画のサイズが形式の許容範囲外です
movie-bad-rate = フレームレートを使用できません
movie-bad-sound = 音声のサンプルレートまたはチャンネル数が形式に適合しません
movie-no-pixels = フレームに8ビットRGBAピクセルがありません
movie-no-frames = 動画にフレームがありません
movie-encoder-failed = システムのエンコーダーに失敗しました
brush-group-blend = ブレンド

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = 日本語
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = .
number-group = ,

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = 通常
blend-darken = 比較（暗）
blend-multiply = 乗算
blend-color-burn = 焼き込みカラー
blend-linear-burn = 焼き込み（リニア）
blend-subtract = 減算
blend-darker-color = 比較（暗い色）
blend-lighten = 比較（明）
blend-screen = スクリーン
blend-color-dodge = 覆い焼きカラー
blend-add = 加算
blend-lighter-color = 比較（明るい色）
blend-overlay = オーバーレイ
blend-soft-light = ソフトライト
blend-hard-light = ハードライト
blend-vivid-light = ビビッドライト
blend-linear-light = リニアライト
blend-pin-light = ピンライト
blend-hard-mix = ハードミックス
blend-difference = 差の絶対値
blend-exclusion = 除外
blend-divide = 除算
blend-hue = 色相
blend-saturation = 彩度
blend-color = カラー
blend-luminosity = 輝度
blend-glow-dodge = 発光覆い焼き
blend-add-glow = 加算（発光）
blend-brightness = 明るさ
blend-through = 通過

### namespace: paint
## Sue Paint (crates/sue-paint).

applet-name = Auro Artistic Studio Paint
applet-summary = ペン、ブラシ、塗りつぶし、選択範囲、フィルターを使い、複数のレイヤーでイラストを描画できます。

## anim.rs

register-to-light-table = ライトテーブルに登録
deregister-from-light-table = ライトテーブルから登録解除
edit-timeline = タイムラインを編集
import-audio = オーディオ { $name } をインポート
animation-folder-1 = アニメーションフォルダー 1
new-timeline = 新しいタイムライン
the-movie-has-no-frames = 動画にフレームがありません
the-picture-has-no-size = 画像にサイズがありません
import-movie = 動画 { $name } をインポート
not-an-animation-folder = このフォルダーはアニメーションフォルダーではありません
only-cels-of-this-animation-folder = トラックには、そのアニメーションフォルダー内のセルのみが表示されます。先にレイヤーをそのフォルダーへ移動してください

## anim_ui.rs

name-cel = セル名を設定
canvas-has-timeline-timeline-palette-edits = このキャンバスにはタイムラインがあります。タイムラインパレットで編集してください
animation-folder = アニメーションフォルダー { $value }
new-animation-cel = 新しいアニメーションセル
make-timeline-pick-layer-first = 先にタイムラインを作成し、レイヤーを選択してください
insert-frame = フレームを挿入
delete-frame = フレームを削除
go-frame-cel-give-light-table = セルのあるフレームに移動して、ライトテーブルを設定してください
pick-layer-trace-layer-palette-then = レイヤーパレットでトレース元のレイヤーを選択してから登録してください
layer-cels-light-table-already = このレイヤーはすでにこのセルのライトテーブルにあります
make-timeline-first-animation-timeline-new = 先にタイムラインを作成してください：アニメーション、タイムライン、新しいタイムライン
cel = セル
export-animation-cels = アニメーションセルを書き出す
animation = アニメーション
animated-gif = アニメーションGIF
motion-jpeg-avi-video = Motion JPEG AVI動画
export-animation = アニメーションを書き出す
frames-kib = { $count } フレーム、{ $value } KiB
cannot-export-the-movie = 動画を書き出せません：{ $error }
cannot-export-the-animation = アニメーションを書き出せません：{ $error }
frame = フレーム
cannot-export-frame = フレーム { $value } を書き出せません：{ $error }
exported-frames-to = { $count } フレームを { $dir } に書き出しました
new-timeline-2 = 新しいタイムライン
new-animation-folder = 新しいアニメーションフォルダー
new-animation-cel-2 = 新しいアニメーションセル
specify-cel-show-current-layer-frame = セルを指定：このフレームから現在のレイヤーを表示
delete-key-frame = このフレームのキーフレームを削除
insert-a-frame-here = ここにフレームを挿入
delete-this-frame = このフレームを削除
onion-skin = オニオンスキン
first-frame = 最初のフレーム
previous-frame = 前のフレーム
stop = 停止
play = 再生
next-frame = 次のフレーム
last-frame = 最後のフレーム
loop = ループ
fps = { " " }fps
frame-rate = フレームレート
frames = { " " }フレーム
length-of-the-timeline = タイムラインの長さ
timeline-length = タイムラインの長さ
show-the-current-layer-here = ここに現在のレイヤーを表示
blank-from-here = ここから空白にする
muted = { " "}（ミュート）
move-audio = オーディオを移動
unmute = ミュート解除
mute = ミュート
unmute-audio = オーディオのミュート解除
mute-audio = オーディオをミュート
delete-audio-track = オーディオトラックを削除

## brush.rs

none = なし
weak = 弱
medium = 中
strong = 強
specify-length = 長さを指定
by-percentage = パーセント単位
fade = フェード

## camera.rs

new-camera-folder = 新しいカメラフォルダー
camera = カメラ { $value }
camera-keyframe = カメラのキーフレーム
delete-camera-keyframe = カメラのキーフレームを削除

## canvas.rs

picture = 画像
close-picture-stays-your-project = 閉じる（画像はプロジェクトに残ります）
save = 保存
save-as-ellipsis = 名前を付けて保存...
close = 閉じる
new-ctrl-n = 新規（Ctrl+N）
no-canvas-is-open = キャンバスが開かれていません
pictures-you-make-here-are-saved = ここで作成した画像はAuro Artistic Studioプロジェクトに保存されます
new-ellipsis = 新規...
open-ellipsis = 開く...
cannot-be-moved = { $name } は移動できません
object-picks-vector-lines-pick-vector = オブジェクトツールはベクター線を選択します。ベクターレイヤーを選択してください
not-vector-layer-correct-line-works = { $name } はベクターレイヤーではありません。「線修正」はベクター線で使用できます
arrives-later-sue-paint = { $label } は今後のAuro Artistic Studio Paintで利用可能になります
no-dust-that-small-there = そこにそれほど小さなほこりはありません
remove-dust = ほこりを除去
deselect = 選択解除
invert-selected-area = 選択範囲を反転
expand-selected-area = 選択範囲を拡大
shrink-selected-area = 選択範囲を縮小
clear = クリア
clear-outside-selection = 選択範囲の外側をクリア
fill = 塗りつぶし
scale-rotate = 拡大・縮小／回転
crop = トリミング
create-special-ruler = 特殊定規を作成
move-lines = 線を移動
create-ruler = 定規を作成
move-ruler = 定規を移動
move-layer = レイヤーを移動
gradient = グラデーション
puppet-warp = パペットワープ
click-to-put-pins = クリックしてピンを配置
n-1-pin = 1個のピン
pins = { $count }個のピン
reset = リセット
take-every-pin-away = すべてのピンを取り除く
cancel = キャンセル
zoom-out = ズームアウト
zoom-in = ズームイン
rotate-left = 左に回転
rotate-right = 右に回転
reset-rotation = 回転をリセット
flip = 反転
flip-view-left-right = 表示を左右反転
fit = 全体表示
