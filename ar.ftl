### language: ar

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = فك الترميز، إعادة بناء JPEG
codec-lossless-encode = ترميز دون فقدان
codec-decode-encode = فك الترميز، الترميز
codec-decode = فك الترميز
codec-16-bit-pcm-encode = ترميز PCM ‏16 بت
codec-hex-and-byte-map = خريطة سداسية عشرية وخريطة بايتات
codec-anything-else = أي شيء آخر
codec-built-in = مضمّن

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos (الأكثر حدة)
filter-bicubic = ثنائي التكعيب
filter-bilinear = ثنائي الخطوط (ناعم)
filter-nearest = أقرب جار (فن البكسل)
the-picture-has-no-pixels = لا تحتوي الصورة على أي بكسلات
float-pictures-are-not-converted-yet = لم يُضف دعم تحويل الصور ذات الفاصلة العائمة بعد
jpeg-xl-writing-not-build = كتابة JPEG XL غير متاحة في هذا الإصدار

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = ليس أداة فرعية من Clip Studio Paint
the-file-holds-no-sub-tool = لا يحتوي الملف على أي أداة فرعية
a-picture-the-brush-uses-is-missing = إحدى الصور التي تستخدمها الفرشاة مفقودة
the-file-holds-no-brushes = لا يحتوي الملف على أي فرش
edit-brushes = تحرير الفرش
brushes-library = الفرش
custom-brushes = مخصص

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = قلم حبر
brush-group-marker = قلم تحديد
brush-group-pencil = قلم رصاص
brush-group-pastel = باستيل
brush-group-watercolor = ألوان مائية
brush-group-thick-paint = طلاء كثيف
brush-group-ink = حبر
brush-group-airbrush = فرشاة رش
brush-group-effect = تأثير
brush-group-flower = زهور
brush-group-clothing = ملابس
brush-group-lines = خطوط
brush-group-eraser = ممحاة
trimming-left-no-sound = لم يترك القص أي صوت

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = صورة PNG
jpeg-xl-picture = صورة JPEG XL
jpeg-picture = صورة JPEG
webp-picture = صورة WebP
tiff-picture = صورة TIFF
bmp-picture = صورة BMP
tga-picture = صورة TGA
gif-picture = صورة GIF
qoi-picture = صورة QOI
ico-picture = صورة ICO
ppm-picture = صورة PPM
wav-sound = صوت WAV
flac-sound = صوت FLAC
aiff-sound = صوت AIFF
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4 ‏(H.264)
movie-format-avi-mjpeg = AVI ‏(Motion JPEG)
movie-quality-small = ملف صغير
movie-quality-normal = عادي
movie-quality-high = جودة عالية
movie-padded-note = يتطلب MP4 أن يكون العرض والارتفاع عددين زوجيين؛ ستُضاف بكسل واحدة
movie-no-encoder = لا يحتوي هذا النظام على مُرمّز MP4 ‏(H.264)
movie-no-sound-track = لا يتضمن تنسيق الفيديو هذا صوتًا
movie-wrong-size = يجب أن يكون كل إطار بالحجم نفسه للفيديو
movie-bad-size = حجم الفيديو خارج النطاق الذي يسمح به التنسيق
movie-bad-rate = معدل الإطارات غير صالح للاستخدام
movie-bad-sound = معدل الصوت أو عدد قنواته لا يتوافق مع التنسيق
movie-no-pixels = لا يحتوي الإطار على بكسلات RGBA بدقة 8 بت
movie-no-frames = لا يحتوي الفيديو على إطارات
movie-encoder-failed = فشل مُرمّز النظام
brush-group-blend = مزج

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = العربية
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = .
number-group = ,

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = عادي
blend-darken = تعتيم
blend-multiply = ضرب
blend-color-burn = حرق الألوان
blend-linear-burn = حرق خطي
blend-subtract = طرح
blend-darker-color = اللون الأغمق
blend-lighten = تفتيح
blend-screen = شاشة
blend-color-dodge = تفادي الألوان
blend-add = إضافة
blend-lighter-color = اللون الأفتح
blend-overlay = تراكب
blend-soft-light = ضوء خافت
blend-hard-light = ضوء قوي
blend-vivid-light = ضوء حيوي
blend-linear-light = ضوء خطي
blend-pin-light = ضوء نقطي
blend-hard-mix = مزج قوي
blend-difference = فرق
blend-exclusion = استثناء
blend-divide = قسمة
blend-hue = درجة اللون
blend-saturation = التشبع
blend-color = اللون
blend-luminosity = الإضاءة
blend-glow-dodge = تفادي التوهج
blend-add-glow = إضافة (توهج)
blend-brightness = السطوع
blend-through = تمرير

### namespace: paint
## Sue Paint (crates/sue-paint).

applet-name = Auro Artistic Studio Paint
applet-summary = ارسم وصمّم الرسوم التوضيحية على طبقات باستخدام الأقلام والفرش والتعبئة والتحديدات والمرشحات.

## anim.rs

register-to-light-table = التسجيل في طاولة الإضاءة
deregister-from-light-table = إلغاء التسجيل من طاولة الإضاءة
edit-timeline = تحرير المخطط الزمني
import-audio = استيراد الصوت { $name }
animation-folder-1 = مجلد الرسوم المتحركة 1
new-timeline = مخطط زمني جديد
the-movie-has-no-frames = لا يحتوي الفيلم على إطارات
the-picture-has-no-size = ليس للصورة أبعاد
import-movie = استيراد الفيلم { $name }
not-an-animation-folder = هذا المجلد ليس مجلد رسوم متحركة
only-cels-of-this-animation-folder = يعرض المسار الخلايا الموجودة في مجلد الرسوم المتحركة الخاص به فقط؛ انقل الطبقة إلى ذلك المجلد أولاً

## anim_ui.rs

name-cel = تسمية الخلية
canvas-has-timeline-timeline-palette-edits = تحتوي لوحة الرسم هذه على مخطط زمني؛ حرّره من لوحة المخطط الزمني
animation-folder = مجلد الرسوم المتحركة { $value }
new-animation-cel = خلية رسوم متحركة جديدة
make-timeline-pick-layer-first = أنشئ مخططًا زمنيًا وحدد طبقة أولاً
insert-frame = إدراج إطار
delete-frame = حذف إطار
go-frame-cel-give-light-table = انتقل إلى إطار يحتوي على خلية لإضافته إلى طاولة الإضاءة
pick-layer-trace-layer-palette-then = اختر الطبقة المراد تتبعها من لوحة الطبقات، ثم سجّلها
layer-cels-light-table-already = هذه الطبقة موجودة بالفعل على طاولة الإضاءة الخاصة بهذه الخلية
make-timeline-first-animation-timeline-new = أنشئ مخططًا زمنيًا أولاً: الرسوم المتحركة، المخطط الزمني، مخطط زمني جديد
cel = خلية
export-animation-cels = تصدير خلايا الرسوم المتحركة
animation = رسوم متحركة
animated-gif = GIF متحرك
motion-jpeg-avi-video = فيديو Motion JPEG AVI
export-animation = تصدير الرسوم المتحركة
frames-kib = ‏{ $count } إطار، ‏{ $value } KiB
cannot-export-the-movie = تعذّر تصدير الفيلم: { $error }
cannot-export-the-animation = تعذّر تصدير الرسوم المتحركة: { $error }
frame = إطار
cannot-export-frame = تعذّر تصدير الإطار { $value }: { $error }
exported-frames-to = تم تصدير ‏{ $count } إطار إلى { $dir }
new-timeline-2 = مخطط زمني جديد
new-animation-folder = مجلد رسوم متحركة جديد
new-animation-cel-2 = خلية رسوم متحركة جديدة
specify-cel-show-current-layer-frame = تحديد الخلية: إظهار الطبقة الحالية بدءًا من هذا الإطار
delete-key-frame = حذف الإطار المفتاحي في هذا الإطار
insert-a-frame-here = إدراج إطار هنا
delete-this-frame = حذف هذا الإطار
onion-skin = ورق التتبع
first-frame = الإطار الأول
previous-frame = الإطار السابق
stop = إيقاف
play = تشغيل
next-frame = الإطار التالي
last-frame = الإطار الأخير
loop = تكرار
fps = { " " }إطار/ث
frame-rate = معدل الإطارات
frames = { " " }إطارات
length-of-the-timeline = مدة المخطط الزمني
timeline-length = مدة المخطط الزمني
show-the-current-layer-here = إظهار الطبقة الحالية هنا
blank-from-here = جعل ما بعد هذا الموضع فارغًا
muted = { " "}(مكتوم)
move-audio = نقل الصوت
unmute = إلغاء كتم الصوت
mute = كتم الصوت
unmute-audio = إلغاء كتم الصوت
mute-audio = كتم الصوت
delete-audio-track = حذف المسار الصوتي

## brush.rs

none = لا شيء
weak = ضعيف
medium = متوسط
strong = قوي
specify-length = تحديد الطول
by-percentage = بالنسبة المئوية
fade = تلاشي

## camera.rs

new-camera-folder = مجلد كاميرا جديد
camera = كاميرا { $value }
camera-keyframe = إطار مفتاحي للكاميرا
delete-camera-keyframe = حذف الإطار المفتاحي للكاميرا

## canvas.rs

picture = صورة
close-picture-stays-your-project = إغلاق (ستبقى الصورة في مشروعك)
save = حفظ
save-as-ellipsis = حفظ باسم...
close = إغلاق
new-ctrl-n = جديد (Ctrl+N)
no-canvas-is-open = لا توجد لوحة رسم مفتوحة
pictures-you-make-here-are-saved = تُحفظ الصور التي تنشئها هنا في مشروع Auro Artistic Studio
new-ellipsis = جديد...
open-ellipsis = فتح...
cannot-be-moved = لا يمكن نقل { $name }
object-picks-vector-lines-pick-vector = تحدد أداة الكائن الخطوط المتجهة؛ اختر طبقة متجهة
not-vector-layer-correct-line-works = { $name } ليست طبقة متجهة؛ تعمل أداة تصحيح الخطوط على الخطوط المتجهة
arrives-later-sue-paint = ستتوفر { $label } في إصدار لاحق من Auro Artistic Studio Paint
no-dust-that-small-there = لا توجد ذرات غبار بهذا الصغر هناك
remove-dust = إزالة الغبار
deselect = إلغاء التحديد
invert-selected-area = عكس المنطقة المحددة
expand-selected-area = توسيع المنطقة المحددة
shrink-selected-area = تقليص المنطقة المحددة
clear = مسح
clear-outside-selection = مسح ما خارج التحديد
fill = تعبئة
scale-rotate = تحجيم/تدوير
crop = اقتصاص
create-special-ruler = إنشاء مسطرة خاصة
move-lines = نقل الخطوط
create-ruler = إنشاء مسطرة
move-ruler = نقل المسطرة
move-layer = نقل الطبقة
gradient = تدرج لوني
puppet-warp = تشويه الدمية
click-to-put-pins = انقر لوضع الدبابيس
n-1-pin = دبوس واحد
pins = ‏{ $count } دبابيس
reset = إعادة تعيين
take-every-pin-away = إزالة جميع الدبابيس
cancel = إلغاء
zoom-out = تصغير
zoom-in = تكبير
rotate-left = تدوير لليسار
rotate-right = تدوير لليمين
reset-rotation = إعادة تعيين التدوير
flip = قلب
flip-view-left-right = قلب العرض من اليسار إلى اليمين
fit = ملاءمة
