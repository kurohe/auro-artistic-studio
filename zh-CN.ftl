### language: zh-CN

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = 解码，JPEG 重建
codec-lossless-encode = 无损编码
codec-decode-encode = 解码、编码
codec-decode = 解码
codec-16-bit-pcm-encode = 16 位 PCM 编码
codec-hex-and-byte-map = 十六进制与字节映射
codec-anything-else = 其他
codec-built-in = 内置

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos（最清晰）
filter-bicubic = 双三次
filter-bilinear = 双线性（柔和）
filter-nearest = 最近邻（像素画）
the-picture-has-no-pixels = 图像没有像素
float-pictures-are-not-converted-yet = 暂不支持转换浮点图像
jpeg-xl-writing-not-build = 当前构建版本不支持写入 JPEG XL

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = 不是 Clip Studio Paint 子工具
the-file-holds-no-sub-tool = 文件中不包含子工具
a-picture-the-brush-uses-is-missing = 缺少画笔使用的图像
the-file-holds-no-brushes = 文件中不包含画笔
edit-brushes = 编辑画笔
brushes-library = 画笔
custom-brushes = 自定义

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = 钢笔
brush-group-marker = 记号笔
brush-group-pencil = 铅笔
brush-group-pastel = 粉彩
brush-group-watercolor = 水彩
brush-group-thick-paint = 厚涂
brush-group-ink = 墨水
brush-group-airbrush = 喷枪
brush-group-effect = 效果
brush-group-flower = 花卉
brush-group-clothing = 服装
brush-group-lines = 线条
brush-group-eraser = 橡皮擦
trimming-left-no-sound = 裁剪后没有留下声音

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = PNG 图像
jpeg-xl-picture = JPEG XL 图像
jpeg-picture = JPEG 图像
webp-picture = WebP 图像
tiff-picture = TIFF 图像
bmp-picture = BMP 图像
tga-picture = TGA 图像
gif-picture = GIF 图像
qoi-picture = QOI 图像
ico-picture = ICO 图像
ppm-picture = PPM 图像
wav-sound = WAV 音频
flac-sound = FLAC 音频
aiff-sound = AIFF 音频
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4（H.264）
movie-format-avi-mjpeg = AVI（Motion JPEG）
movie-quality-small = 小文件
movie-quality-normal = 普通
movie-quality-high = 高质量
movie-padded-note = MP4 要求宽度和高度为偶数：将添加一个像素
movie-no-encoder = 此系统没有 MP4（H.264）编码器
movie-no-sound-track = 此视频格式不包含声音
movie-wrong-size = 每一帧都必须与视频尺寸相同
movie-bad-size = 视频尺寸超出该格式允许的范围
movie-bad-rate = 帧速率不可用
movie-bad-sound = 音频采样率或声道数与该格式不兼容
movie-no-pixels = 帧没有 8 位 RGBA 像素
movie-no-frames = 视频没有帧
movie-encoder-failed = 系统编码器执行失败
brush-group-blend = 混合

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = 简体中文
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = .
number-group = ,

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = 正常
blend-darken = 变暗
blend-multiply = 正片叠底
blend-color-burn = 颜色加深
blend-linear-burn = 线性加深
blend-subtract = 减去
blend-darker-color = 深色
blend-lighten = 变亮
blend-screen = 滤色
blend-color-dodge = 颜色减淡
blend-add = 相加
blend-lighter-color = 浅色
blend-overlay = 叠加
blend-soft-light = 柔光
blend-hard-light = 强光
blend-vivid-light = 亮光
blend-linear-light = 线性光
blend-pin-light = 点光
blend-hard-mix = 实色混合
blend-difference = 差值
blend-exclusion = 排除
blend-divide = 划分
blend-hue = 色相
blend-saturation = 饱和度
blend-color = 颜色
blend-luminosity = 明度
blend-glow-dodge = 发光减淡
blend-add-glow = 添加（发光）
blend-brightness = 亮度
blend-through = 穿透

### namespace: paint
## Sue Paint (crates/sue-paint).

applet-name = Auro Artistic Studio Paint
applet-summary = 使用钢笔、画笔、填充、选区和滤镜，在多个图层上绘制插画。

## anim.rs

register-to-light-table = 注册到灯箱
deregister-from-light-table = 从灯箱中取消注册
edit-timeline = 编辑时间轴
import-audio = 导入音频 { $name }
animation-folder-1 = 动画文件夹 1
new-timeline = 新建时间轴
the-movie-has-no-frames = 视频没有帧
the-picture-has-no-size = 图片没有尺寸
import-movie = 导入视频 { $name }
not-an-animation-folder = 该文件夹不是动画文件夹
only-cels-of-this-animation-folder = 轨道只显示其动画文件夹中的动画格：请先将图层移入该文件夹

## anim_ui.rs

name-cel = 命名动画格
canvas-has-timeline-timeline-palette-edits = 此画布包含时间轴：请在“时间轴”面板中编辑
animation-folder = 动画文件夹 { $value }
new-animation-cel = 新建动画格
make-timeline-pick-layer-first = 请先创建时间轴并选择一个图层
insert-frame = 插入帧
delete-frame = 删除帧
go-frame-cel-give-light-table = 转到包含动画格的帧，为其设置灯箱
pick-layer-trace-layer-palette-then = 在“图层”面板中选择要描摹的图层，然后注册
layer-cels-light-table-already = 此图层已经位于该动画格的灯箱中
make-timeline-first-animation-timeline-new = 请先创建时间轴：动画、时间轴、新建时间轴
cel = 动画格
export-animation-cels = 导出动画格
animation = 动画
animated-gif = 动态 GIF
motion-jpeg-avi-video = Motion JPEG AVI 视频
export-animation = 导出动画
frames-kib = { $count } 帧，{ $value } KiB
cannot-export-the-movie = 无法导出视频：{ $error }
cannot-export-the-animation = 无法导出动画：{ $error }
frame = 帧
cannot-export-frame = 无法导出帧 { $value }：{ $error }
exported-frames-to = 已将 { $count } 帧导出到 { $dir }
new-timeline-2 = 新建时间轴
new-animation-folder = 新建动画文件夹
new-animation-cel-2 = 新建动画格
specify-cel-show-current-layer-frame = 指定动画格：从此帧开始显示当前图层
delete-key-frame = 删除此帧上的关键帧
insert-a-frame-here = 在此处插入一帧
delete-this-frame = 删除此帧
onion-skin = 洋葱皮
first-frame = 第一帧
previous-frame = 上一帧
stop = 停止
play = 播放
next-frame = 下一帧
last-frame = 最后一帧
loop = 循环
fps = { " " }帧/秒
frame-rate = 帧速率
frames = { " " }帧
length-of-the-timeline = 时间轴长度
timeline-length = 时间轴长度
show-the-current-layer-here = 在此处显示当前图层
blank-from-here = 从此处开始留空
muted = { " "}(静音)
move-audio = 移动音频
unmute = 取消静音
mute = 静音
unmute-audio = 取消音频静音
mute-audio = 静音音频
delete-audio-track = 删除音轨

## brush.rs

none = 无
weak = 弱
medium = 中
strong = 强
specify-length = 指定长度
by-percentage = 按百分比
fade = 淡化

## camera.rs

new-camera-folder = 新建摄像机文件夹
camera = 摄像机 { $value }
camera-keyframe = 摄像机关键帧
delete-camera-keyframe = 删除摄像机关键帧

## canvas.rs

picture = 图片
close-picture-stays-your-project = 关闭（图片仍保留在项目中）
save = 保存
save-as-ellipsis = 另存为...
close = 关闭
new-ctrl-n = 新建（Ctrl+N）
no-canvas-is-open = 当前没有打开的画布
pictures-you-make-here-are-saved = 在此创建的图片会保存在你的 Auro Artistic Studio 项目中
new-ellipsis = 新建...
open-ellipsis = 打开...
cannot-be-moved = 无法移动 { $name }
object-picks-vector-lines-pick-vector = 对象工具用于选取矢量线：请选择矢量图层
not-vector-layer-correct-line-works = { $name } 不是矢量图层：“线条校正”仅适用于矢量线
arrives-later-sue-paint = { $label } 将在后续版本的 Auro Artistic Studio Paint 中推出
no-dust-that-small-there = 此处没有那么小的灰尘
remove-dust = 去除灰尘
deselect = 取消选择
invert-selected-area = 反选区域
expand-selected-area = 扩大选区
shrink-selected-area = 缩小选区
clear = 清除
clear-outside-selection = 清除选区外的内容
fill = 填充
scale-rotate = 缩放/旋转
crop = 裁剪
create-special-ruler = 创建特殊尺子
move-lines = 移动线条
create-ruler = 创建尺子
move-ruler = 移动尺子
move-layer = 移动图层
gradient = 渐变
puppet-warp = 木偶变形
click-to-put-pins = 单击以放置控制点
n-1-pin = 1 个控制点
pins = { $count } 个控制点
reset = 重置
take-every-pin-away = 移除所有控制点
cancel = 取消
zoom-out = 缩小
zoom-in = 放大
rotate-left = 向左旋转
rotate-right = 向右旋转
reset-rotation = 重置旋转
flip = 翻转
flip-view-left-right = 左右翻转视图
fit = 适应窗口
