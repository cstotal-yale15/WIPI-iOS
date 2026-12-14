# API Coverage

This document tracks how completely the emulator implements the API surfaces
visible to emulated apps. It is an audit of the API crates (`wie_wipi_c`,
`wie_wipi_java`, `wie_skvm`, `wie_midp`, `wie_mmpp`) measured against the reference
specifications, and a prioritized list of the biggest gaps to fill in.

Status tags used below:
- **IMPL** — real logic
- **STUB** — empty, returns a dummy/default, or only logs (`tracing::warn`) without doing the work
- **MISSING** — the class/function is not defined at all

## Reference Sources

See also `CONTRIBUTING.md`.

| Surface | Reference | Notes |
|---------|-----------|-------|
| WIPI Java (`org.kwis.*`) | [WIPI Java API 1.1.1](https://nikita36078.github.io/J2ME_Docs/docs/WIPI_API_1_1_1) | Javadoc, 2003 |
| KTF extensions | [KTF WIPI API](https://nikita36078.github.io/J2ME_Docs/docs/KTF_WIPI_API) | `com.ktf.kfc`, `wec` |
| LGT ez-java (`mmpp.*`) | [LG MMPP API](https://nikita36078.github.io/J2ME_Docs/docs/LG_MMPP_API) | MIDP 1.0 + MMPP, LG Telecom's platform before WIPI. What the platform reports (properties, key codes, font sizes) is read from the data tables of LG's own emulator |
| SKVM / SKT (`com.skt.m.*`, `com.xce.*`) | SKVM API (web.archive, xce.co.kr) | 24 classes |
| WIPI-C ABI | WIPI 1.2.1 Spec + `wipi_types` / `wipic_sys` SDK | Spec server currently down; SDK is the working reference |
| MIDP / CLDC | [MIDP 2.0](https://nikita36078.github.io/J2ME_Docs/docs/midp-2.0), CLDC 1.1 | `wie_wipi_java` and `wie_midp` build on this |

## Coverage Summary

| Crate | Surface | Implemented | Biggest gaps |
|-------|---------|-------------|--------------|
| `wie_wipi_c` | WIPI-C (104 fns) | ~66% | fonts, audio control, network, UIC widgets |
| `wie_wipi_java` | `org.kwis.*` | ~62% | LWC widgets (20 classes missing), `msf.core`/`msf.io` networking, Display capability queries |
| `wie_skvm` | `com.skt.m.*`, `com.xce.*` | ~65% of 262 methods; every class, method and field the 90 SKT titles link against | Device control, SISImage, 3D, SMS |
| `wie_midp` | `javax.microedition.*` | ~60% | Alert/Form/Command, media.control |
| `wie_mmpp` | LGT `mmpp.*` (LG MMPP) | 8 of 14 classes; everything the 105 ez-java titles link against | TextFieldX Hangul/symbol input, MathFP trigonometry, `mmpp.media.phrase`, Beep, LED |
| carrier ext | KTF `kfc`/`wec` | 0% | entire namespaces unimplemented |

## WIPI-C (`wie_wipi_c`)

Grouped by `api/` submodule. Database and the core graphics pipeline are solid;
fonts, audio control, networking, and the UIC widget system are the weak spots.

- **kernel** — memory (alloc/calloc/free), timers (def/set_timer), resources,
  printk/sprintk are IMPL. STUB: `unset_timer` (cannot cancel), `get_total_memory`
  / `get_free_memory` (hardcoded), `get_cur_program_id`, `set_system_property`.
- **graphics** — framebuffer, put_pixel, fill/draw rect/line/arc, image
  decode/draw, copy_area, offscreen buffers, RGB<->pixel are IMPL. STUB: all
  font metrics (`get_font`, `get_font_height/ascent/descent` return constants).
- **database** — fully IMPL (stream + record modes, KTF variants, write-through).
- **media** — `clip_put_data`, `play`, `stop`, `vibrator` and the volume
  (`get/set_volume`, `clip_get/set_volume`, `get_default_volume`: one device
  volume, of which only silence is applied) are IMPL. STUB: `pause`, `resume`,
  `record`, `set/get_mute_state`, `clip_get_type/info`.
- **net** — `connect`, `close`, `socket_close` are STUB (fail immediately).
- **uic** — entire WIPI native widget surface is STUB
  (`create_application_context`, `get_class`, `create`, `destroy`, `get_menu_item`).
- **util** — `htons` IMPL. **misc** — `back_light` STUB.

## WIPI Java (`wie_wipi_java`, `org.kwis.*`)

Two kinds of gap: stubbed methods on existing classes, and classes that are not
defined at all (measured against WIPI Java API 1.1.1).

### Stubbed methods on existing classes

- **lcdui.Graphics** — mostly IMPL; STUB: `getPixel`, `get/setPixels`,
  `getRGBPixels`, `fillPolygon`, `drawPolygon`. `encodeImage` answers the BMP of a
  region (2026-10-15).
- **lcdui.Image** — core IMPL; STUB: `loadImage`, `createSubImage`, animation
  (`isAnimated`/`play`/`stop`), `setTransparentColor`.
- **lcdui.Display** — capability queries now report against the 16bpp RGB565
  color framebuffer: `isColor` (true), `numColors` (65536), `getBitsPerPixel`
  (16), `hasRepeatEvents` (true — the runtime delivers key repeat). Still STUB:
  `hasPointerEvents`/`hasPointerMotionEvents` (false — no pointer events in the
  engine yet), `getKeyName`, `flush`, `grabKey`/`ungrabKey`, listeners.
- **media.Clip** — construction + `getType` IMPL; STUB: `setVolume`,
  `setPosition`, `getPosition`, `setStopTime`, `getStopTime`, `getVolume`,
  `setListener`, `setBuffer`.
- **media.Player** — `play(Clip)`/`stop(Clip)` IMPL; `BaseClip` variants
  (pause/stop/resume/play/record) STUB.
- **media.Volume** — `set`/`get` IMPL; mute + default-volume STUB.
- **db.DataBase** — CRUD IMPL; STUB: `sortRecord`, `getAccessMode`,
  `getDataBaseSize`, `getLastModified`, `deleteDataBase(String,int)`.
- **lwc** — a shown shell draws and drives its labels, text components, buttons
  and `com.ktf.kfc.ChoiceText` (see the 2026-11-28 runtime entry); geometry
  (`getX`/`getY`/`getWidth`/`getHeight`, `configure`), `Component.keyNotify` and
  layout are STUB, and text takes digits only.
- **handset.BackLight** — all STUB.

### Missing classes (defined in 1.1.1, absent here)

- **org.kwis.msp.lwc** (16): ButtonComponent, ChangeListener,
  CheckboxComponent, CheckboxGroup, Command, CommandBarComponent,
  CommandListener, DateFieldComponent, Decorator,
  ImageComponent, ListComponent, ListItemComponent, ProgressComponent,
  ProxyCard, ScrollbarComponent, TickerComponent. (Defined now:
  GrabKeyListener, ActionListener, FormComponent (extends
  ContainerComponent), LabelComponent (extends Component) — the last two
  unblocked KTF boot crashes — and DialogComponent, which unblocked three
  LGT links.)
- **org.kwis.msp.lcdui** (3): DisplayProxy, JletStateChangeException,
  SystemEventListener. (InputMethodListener defined — interface
  `void notifyTextChanged(char[],int,int)`; unblocked KTF boot crashes.)
- **org.kwis.msp.handset** (1): Call. (LED defined: static getCount/set/get.)
- **org.kwis.msp.media** (0): MediaUnsupportedException defined (extends
  RuntimeException).
- **wec (KTF)** — OEMDevice defined (static getAddressBook/getSYSTheme,
  return null = unsupported). AddressBook/SYSTheme still missing.
- **org.kwis.msp.db** (3): DataComparatorInteger, DataComparatorString,
  DataFilterInteger.
- **org.kwis.msf.core** (3, whole package): Kernel, ProgramExitException, Shared.
- **org.kwis.msf.io** (4): HttpSocket, Socket, URL, Message.

## SKVM / SKT (`wie_skvm`)

Measured against the SKVM API archive (24 classes) and the bytecode of the 90
SKT titles in the library (`tools/scan`): every class, method and field those
titles link against is defined (2026-10-15) and the static scan reports nothing
missing. File I/O, the input method and the Toolkit are complete; audio control,
Device, SISImage and 3D are thin.

- **IMPL**: XFile / FileInputStream / FileOutputStream (file I/O), Vibration,
  MathFP, ProgressBar, Graphics2D (`drawImage`, `createMaskableImage`, pixel
  access, `invertRect`), Toolkit (fonts, images, `splitString`), XDisplay
  `drawImageEx` (a Graphics2D draw of its fifth argument) / `clear`, `WieAudioClip` playback
  (open/play/loop/stop/close via backend SMAF audio), ByteToCharEUC_KR on its
  `ByteToCharConverter` base (undocumented xce EUC-KR decoder; games construct
  it for Korean text), **TextComponentHandler + TextComponent** (the handset's
  keypad input method: 천지인 Hangul, English multi-tap, digits — see below),
  XEventHandler, InputMethodHandler, XTextField (text state, keypad input,
  paint), AudioSystem.getMaxVolume / getVolume / setVolume (the device volume
  in tenths).
- **STUB**: Device (setColorMode/backlight/keytone/…;
  isKeyToneEnabled exists but returns a constant), BackLight, Call, PhoneBook,
  SISImage, SMS (partly), Graphics3D / Object3D (3D), Graphics2D.captureLCD,
  XDisplay copyLCD / refresh (refresh requests a redraw), XFile.fsavail /
  fsused (constants: 10 MB free, 0 used), `com.xce.net.Socket` PPP controls
  and `XBrowser.setNetworkMode` (no network), Toolkit.paintPopup.

- **LBMP image format** (2026-09-28): the SKVM LCD bitmap decoder now covers the
  whole format. Header is six LE u32s (`LBMP`, type, width, height, size, mask).
  Type 8 = RGB332, 16 = RGB565, **2 = 4-level grayscale as two 1bpp planes** (high
  then low bit, each `size` bytes). 1bpp planes — including the **transparency
  mask** appended when `mask != 0` — pack eight rows per byte column-wise (byte
  `(y/8)*width + x`, bit `y%8`, LSB = top row); a set mask bit is transparent.
  Verified bit order/polarity on real assets (삼국지연의2 text images read
  upright only LSB-first; Chaos블레이드 tile masks match the fill color 324/324
  pixels). In the SKT library 2,024 of 2,811 LBMPs carry a mask and 47 are
  grayscale, all previously drawn opaque or rejected: 삼국지연의2 map tiles and
  "Press Any Key", 웰루시아 story text/illustrations, 더팜1 (was stuck on the
  title after the grayscale decode error) now render.

- **MC_grpGetFont sizes** (2026-09-28 sweep, first 40 s of 16 KTF + 72 LGT titles):
  games ask for size 8 (SMALL) almost exclusively — 1,539 calls across 17 LGT
  titles and 메이플스토리 도적편 (KTF) — with size 0 (MEDIUM) in 7 LGT titles
  (데몬헌터, 라그나로크 바이올렛, 라테일, 미니게임천국4, 이터니티) and size 16 once
  (라테일). Every pixel-verified layout we have (메이플 KTF dialogue box, 이스핀편
  buttons) is a size-8 request, so SMALL = the 12px cell we render. `get_font`
  still returns 0 and `get_font_height` ignores the handle, so MEDIUM/LARGE
  render at 12px too; making the handle carry the size and measuring the
  medium/large cells on the titles above is the open item.
- **SK-VM key codes and system properties** (2026-09-28, from the bytecode of the
  20 SKT titles in our library via javap): games test raw key codes in
  `keyPressed` — soft keys 129/131 (Chaos블레이드, 닥터k, 더팜1, 미니동화TING,
  삼국지연의2), call/end 190/191 (닥터k, 미니고치), volume 194/195 (six titles),
  direction 141/142/145/146, fire 148, clear 8. Our old 6/7/10/-1/13/14 values
  only appeared as unrelated constants, so `MIDPKeyCode` now uses the SK-VM
  numbering for soft/call/end/volume too. Properties: every title reads
  `m.CARRIER`/`m.MIN`/`m.MODEL`/`m.VENDER` (often with `.getBytes()`, which NPEs
  on a missing key), five read `m.SK_VM` (`equals("10")` or `parseInt`), one
  `m.COLOR`; `m.MODEL`/`m.SKT_API` are now set. Verified by a soft-key probe
  on the old vs new codes: 노리타이쿤 opens its build menu and 더팜1 advances
  its dialogue on the right soft key only with 131, and 엑스맨 backs out of the
  difficulty screen only with 129. `m.SK_VM` 10 vs 20 showed no observable
  difference in the first 40 s of any SKT title, so it stays "10". **MIDlet-Key**: 11 titles
  ship a `SecureUtil` that exits with "인증키가 존재 하지 않습니다" when
  `getAppProperty("MIDlet-Key")` is empty, but every `.msd` in the library
  already carries `MIDlet-Key`/`Key2`/`Key4` from the original download, so no
  key derivation is needed for these packages (미니고치 has neither).

- **SK-VM link gaps** (2026-10-15, static scan of the 90 titles, then 40 s
  sweeps with OK every 3 s): everything the titles reference and nothing defined
  is now defined, and `tools/scan/missing.py` (which now also checks the
  superclass and interfaces a title's own class declares, and sees the
  methods Toolkit registers through a macro) reports nothing missing.
  - `com.xce.lcdui.TextComponentHandler` (15 titles) and the `TextComponent`
    interface ten of them implement: the platform's keypad input method. A title
    fetches the one handler, registers its component, forwards its key presses
    and receives the characters through the component's `insert` / `replace` /
    `delete`. `wie_skvm::ime` is that automata as a pure state machine, kept in
    the handler's fields: 천지인 Hangul (keys 1/2/3 are the strokes ㅣㆍㅡ, 4..0
    the consonants with multi-tap, a 받침 moves to the next syllable before a
    vowel), English lower/upper multi-tap (the SPH-W8300 tables), digits; `*`
    cycles the mode and `#` is a space. `getInputMode` answers the bit the
    titles switch on for their indicator — 16 Hangul, 1 capitals, 2 small
    letters, 8 digits, 4 symbols, the order 웰루시아 draws them in — and the
    handler starts in Hangul. A key the method does not take ends the
    composition and is reported untaken so the title's own key handling runs;
    releases are untaken and repeats swallowed (a held key must not spray
    glyphs). 미니고치 and 서울타이쿤 reach their name-entry screens.
  - `javax.microedition.lcdui.Image.<init>()` (6 titles, 5 of them dead at
    start): the SK-VM Image is constructible. The titles make placeholders
    (포켓올림픽 fills fields with them) or touch the class (디지몬 RPG II). It is a
    0×0 image; `Image::image` / `canvas` no longer divide by a zero width.
  - `XDisplay.clear` (코인마스터: blacks the target from the given origin, over
    the given image's size), `XEventHandler.eventHandler.restoreDisplay` (a
    redraw request), `com.xce.net.Socket.setPPPPreserveTime` / `PPPClose` and
    `com.xce.jam.XBrowser.setNetworkMode` (nothing to keep or close),
    `com.xce.io.ByteToCharConverter` (the abstract base a title's field is
    typed as; the NoClassDefFoundError 다크슬레이어2 swallowed on every text
    decode), `com.sun.midp.lcdui.InputMethodHandler` (a mode number
    댄스배틀오디션 sets and reads back), `Displayable.repaintIM` (a no-op the
    TextComponent titles override), `TextField` (7 titles `getstatic` its
    constants, which javac did not inline for them) as a real Item, and the
    Graphics methods 어스토니시아ep3's Graphics wrapper mirrors: stroke style,
    colour components, `getImage`, `getPixel16` / `setPixel16` / `dumpRGB565`
    (16-bit pixel access by linear offset).
  - Values the titles divide by or scan: `AudioSystem.getMaxVolume` answers
    10 (was 0 — 센티멘탈러브 divided by it at start), `XFile.fsavail` 10 MB
    (was 0 — 택티컬퀘스트 showed "공간이 없습니다" and asked to exit), and the
    property `m.EXT_SW` is "" (드래곤아이즈 `equals("600")` and 택티컬퀘스트's
    character scan NPE'd on null).
  - RustJava: a `CONSTANT_Utf8` holds modified UTF-8 (`C0 80` for NUL, a
    supplementary character as its two surrogates in three bytes each);
    포트리스's `g.class` has `C0 80` in its strings and was a ClassFormatError
    on load. `System.exec` (택티컬퀘스트 hands over to "XCE") is logged and
    ignored, `PrintStream.println([B)` prints the bytes as text.
  - `XDisplay.drawImageEx(g, image, tx, ty, src, sx, sy, sw, sh, mode)` draws
    its **fifth** argument — `Graphics2D.getGraphics2D(g).drawImage(tx, ty, src,
    sx, sy, sw, sh, mode)` in the vendor's own Java (sktemu's copy of it) — and
    the second image is unused. It had been read the other way round, with the
    second image as the source and the fifth as a mask; 다크슬레이어2, the one
    title in the library that calls it, passes null second and a 240x1 strip
    fifth, so every row of its screen transition threw NullPointerException
    (swallowed) and the title sat on a black screen behind 400 refreshes.
  - `XFile(String jarfile, String name)` opens an entry of another JAR in the
    application's storage (type `FILE_JAR`), read like a resource:
    `available`, `read`, `close`. It threw IOException as unsupported;
    프린세스메이커4 keeps its whole script in `data.jar` (`data<n>.txt`, 73
    entries) beside the application JAR, so every scene was an empty backdrop
    with the IOException and the NullPointerException that follows swallowed
    — 124 pairs in 40 s, in a run the sweep counted as OK (2026-11-28). None of
    the references implements this constructor; the meaning is taken from the
    signature and the title's call (`new XFile("data.jar", "data" + n +
    ".txt")`, `available()`, one `read` of that size, `close()`).
    Result: both copies go from a black screen to 36 distinct frames in 40 s (SK-VM 82 to 84 of 90).
  - Result: 82 of the 90 titles progress in a 40 s run with OK every 3 s, 70 before and none worse. 디지몬 RPG II, 코인마스터, 포켓올림픽, 바운티블루스, 어스토니시아ep3, 드래곤아이즈, 센티멘탈러브 and 포트리스 no longer fail at start, 테일즈 오브 히어로즈 gets past the screen it sat on, 미니고치 (both copies) and 서울타이쿤 reach their name entry, 택티컬퀘스트 its character-name screen (one swallowed ArrayIndexOutOfBoundsException in its paint). Every changed title was looked at on contact sheets. The 44-title KTF / LGT WIPI / ez-java sample (16 s) is identical to the baseline, so the shared MIDP and RustJava changes cost nothing there.
  - Still failing: 다크슬레이어2 (both copies: draws its logo, then a black screen and no further drawing — open, see NEXT_SESSION), 크레이지버스 (`m.V3` / `m.A3`, a vector package the jar does not ship and no reference names), 메이플스토리 전사편 J2ME 호환판 (a bare J2ME jar without an .msd, "Unknown archive format"); 어스토니시아ep1 / ep2, 레스토랑타이쿤2006 and 불멸의용병 sit on a title or menu that OK does not advance (digit keys), which is the key script, not the runtime.

## MIDP (`wie_midp`, `javax.microedition.*`)

`wie_wipi_java` is built on top of this layer, so its gaps affect WIPI too.

- **IMPL**: Graphics (drawing; honors the current Font size in draw/metrics;
  the SK-VM extras stroke style, colour components, `getImage` and 16-bit
  pixel access), Font (the point size and line height of the three sizes are
  platform data, `wie.midp.font.sizes`; `getDefaultFont` is one shared
  instance), Image (with the SK-VM's public no-argument constructor: an empty
  image), TextField (text, constraints, keypad digits and CLR, painted as a
  box), Canvas / GameCanvas (repaint is null-safe before the canvas is shown;
  `showNotify` / `hideNotify`; `serviceRepaints` services a pending repaint and
  nothing else), Displayable.isShown, Display lifecycle (`isColor`, `numColors`),
  RecordStore CRUD with `enumerateRecords`, `deleteRecordStore` and
  `RecordStoreNotFoundException` for a store opened without `createIfNecessary`,
  SmafPlayer, MIDlet init.
- **STUB**: Alert (setType/setTimeout/setString), Form (append), Command
  dispatch, ChoiceGroup, `notifyDestroyed`, `notifyPaused`,
  RecordStore close/list, Font face/style rendering (size only),
  `javax.microedition.io`: the Generic Connection interfaces and `Connector`
  exist, every `open` throws `ConnectionNotFoundException` (no network).
- **MISSING / thin**: `media.control`, `pki`; Manager only handles SMAF.
- **Platform data**: what a platform's handsets report differs, and the platform
  crate hands it to this layer as system properties instead of this layer knowing
  platforms. `wie.midp.keymap` lists `internal=application[:action]` key codes
  (`keyPressed` argument and `getGameAction` result per `MIDPKeyCode`; without it
  the SK-VM codes are reported as before), `wie.midp.graphics` names the class
  every Graphics is an instance of, `wie.midp.font.sizes` gives `points:height`
  for SIZE_SMALL, SIZE_MEDIUM and SIZE_LARGE, `wie.midp.softkeyBand` gives the
  rows at the bottom of the display that a Canvas does not report (see "An SK-VM
  Canvas is sixteen rows shorter than the display" below).

## LG MMPP / ez-java (`wie_mmpp`, `wie_j2me`)

LG Telecom's Java platform before WIPI: MIDP 1.0 / CLDC 1.0 with LG's MMPP
extensions. Titles come as a zip with a `DESC.jad` and a JAR, and `wie_j2me`
runs them on `wie_midp` + `wie_mmpp`.

- **Loader**: an archive with a JAD and a JAR is a MIDlet suite
  (`J2MEEmulator::loadable_archive`). `MIDletX-LCD-Size: w,h` of the descriptor
  sets the LCD through `Screen::resize`; a descriptor with other `MIDletX-`
  attributes and no size is a build for the first, 120x143 handsets. The manifest
  in the JAR names the MIDlet class and the descriptor's is only the fallback:
  미니미니트레인's descriptor, rewritten by the download server, names a class the
  JAR does not have. `archive_title` / `archive_id` / `archive_icon` read the name
  and the largest icon (`MIDletX-Big-Icon`, `MIDletX-Medium-Icon`, then the
  MIDlet's own).
- **What the platform reports** follows the data tables of LG's own emulator
  (`midp3.exe`): `microedition.encoding=KSC5601`, `platform=j2me`, `locale=ko`,
  `profiles=MIDP-1.0`, `configuration=CLDC-1.0`, `phone.model=CPD525/1.0`; key
  codes -1..-5 for the arrows and fire, -6/-7 soft keys, -8 clear, -10 send, with
  `7`/`9`/`*`/`#` as GAME_A..D; every Graphics a `GraphicsX` (titles downcast).
- **Fonts**: LG's emulator creates its fonts 9, 11 and 15 pixels high and, for the
  usual MEDIUM one, 5 pixels wide per character, 10 for Hangul. Titles count on
  that width. 만마전 and SD한국전쟁 break their dialogue after a fixed 22 or 33
  half-width characters, which fills their text boxes exactly at 5 px and ran out
  of them at the 6.67 px of the default MIDP font; 슈퍼액션히어로 wraps to 98 px
  into a 16-line array, which overflowed. Hence `6.75:9,7.5:11,10.5:15`: point
  sizes that give 9, 10 and 14 px wide Hangul in the bundled font.
- **IMPL**: `GraphicsX` (alpha 0..256, XOR colour, getPixel/setPixel, capture,
  polygons), `MediaPlayer` (SMAF; volume "0".."5", loop), `Vibration`,
  `BackLight` (accepted, no effect), `MathFP` (20.12: arithmetic, parse,
  toString), `Phone.getProperty` (MIN, LCD width/height/colour depth, battery and
  signal levels), `TextFieldX` (numeric and roman multi-tap entry, caret, paint).
- **STUB**: `Phone.placeCall` / `invokeWAPBrowser`, `ContentsManager.setCurrent*`
  (report SUCCESS), `TextFieldX` Hangul and symbol modes (`nextInputMode` cycles
  small/caps/numeric).
- **MISSING**: `MathFP` sin/cos/tan/log/exp/pow/sqrt, `mmpp.media.Beep`, `LED`,
  `mmpp.media.phrase.*`, `com.velox.SISAniImage`. None is referenced by the 105
  titles of the library: a static scan of every class file (`tools/scan`) finds no
  missing class, method or field.
- **Status** (2026-10-07, 105 titles, 40 s with OK every 3 s): 104 progress, the
  105th (해리포터) plays but stands still without direction keys; no title fails.
  All were also looked at on contact sheets, which is how the text running out of
  its boxes and the erased dialogue of 림오브팬텀 were found: neither shows in
  the sweep's numbers.

## Platform Runtime Gaps (empirical)

- **Synchronised with upstream v0.2.35** (2026-11-29): RustJava 0.7.0 and its
  macro-generated class prototypes, upstream's KTF class area and
  class-offset object headers, the executor's task queues, MIDP
  TextField/List/game layers, Nokia DirectGraphics and WIPI C text
  components came in; the fork keeps its WIPI C database and graphics, its
  LGT Java runtime, the LWC shell, four-digit PHONENUMBER (MIN follows the
  configurable phone number) and SK-VM Korean input. Four upstream changes
  were walked back for the titles here: the whole guest heap is mapped
  again and threads keep 1 MB stacks (with only allocated pages mapped,
  LGT 리듬페스티발, 라그나로크 바이올렛, KTF 생존일기 and 트랜스포머 read past
  their allocations and faulted); SK-VM's mutable images start transparent
  (`wie.midp.transparentImages`; 당골왕 composed its layers on white
  blocks) while the other platforms follow MIDP's white, which also makes
  LGT 학교가는길's opening notice visible; and a JAR that carries its own
  com/skt/m or com/xce classes runs as MIDP (메이플스토리 전사편 J2ME 호환판
  brings its own SK-VM shim, which platform-first class loading would
  otherwise hide). Sweeps after the sync: KTF 321, LGT 79, SK-VM 90 and
  ez-java 105 keep every status (LGT 게임빌2010프로야구 and SK-VM
  택티컬퀘스트 improved); frame differences are the task order of the new
  executor, and text positions are unchanged.
- **Java titles expose their heap to the front end** (2026-12-01):
  `Emulator::java_heap` gives a front end the integers of a J2ME or SK-VM
  title (static fields of loaded classes, fields of live objects, elements of
  primitive arrays) to find and change, as `Emulator::memory` does for the
  ARM platforms. `RustJavaHeap` walks the VM's own classes and objects
  (RustJava `Jvm::class_names`/`heap_objects`); a slot is a class and an
  index, or an object identity and an index, and a write converts to the
  slot's type. Checked with the app's cheats: freezing the demo MIDlet's miss
  count shows it on screen, and an SK-VM title searches in about 20 ms.
- **Text entry goes through the host** (2026-12-01): since the sync the WIPI
  C input method, the WIPI Java `InputMethodHandler` and SK-VM's
  `XTextField` take typed text from the platform's text entry instead of the
  placeholder ("temp") or the bare key character they used to commit. Two
  cases must not reach the host: LGT 그랜드체이스 feeds `MC_imHandleInput` a
  '1' of its own while setting the method up (a text entry opened at
  launch), and KTF 대통령타이쿤 passes every key of its name field to
  `notifyKeyInput` (DOWN and CLR opened one too). The C method asks only for
  the key the user pressed last (`EventQueue::last_keydown`), the Java
  handler only for 0-9, `*` and `#`. Checked on 대통령타이쿤 and
  생과일타이쿤파이널's name entries, where the typed name lands in the field.
- **The older KTF client images run** (2026-11-29): 텐가이, 영웅전설3 하얀마녀
  and 테일즈판타지 stopped at "Unsupported KTF client.bin format". Their
  `client.bin` is a relocatable module from an earlier generation of the
  platform (`runtime::relocatable`), and it meets the platform differently from
  the current images: its entry asks one function for an interface by name
  (`MNInterface`, platform calls by slot: throw, new, arrays, class and member
  lookup, class initialization, type checks), its code calls six routines
  through a table in its own segment (invoke, monitor enter/exit, poll), it
  reaches the running thread through `fp` and a cell in its header, and it keeps
  exception handlers as a chain of `setjmp`-style frame records matched by
  label against each method's exception table. Its classes are records of the
  platform's own shape, except that a parent, an interface or a caught class is
  a cell into the module's name table and instance field offsets restart at
  zero in every class; String constants are objects of the image named by its
  pointer table. `runtime::java::module` runs the entry, fills the routines,
  interns the constants and links and registers every class when the module
  loads (cells rewritten to class records, field offsets moved past the
  parent's, a vtable built), and a call into the module gives it a handler chain
  of its own and a platform stack below its own frames. 텐가이 plays (title,
  menu, character select, stage one), 영웅전설3 reaches its main menu after the
  opening, and 테일즈판타지 its story scenes; the other 318 KTF titles keep
  their sweep status, their frame differences being the ones nondeterministic
  titles show between any two sweeps. Two things on the way: a
  `static final String` of 텐가이 starts with a value its compiler left that is
  no object (the compiled code uses the constant itself), so it starts null; and
  the KTF Java dispatch wrote the return address over the next instruction a
  method's proxy had chosen, which made a handler found for a host method's
  exception unreachable — the proxy's choice now stands (unchanged for every
  other client, which unwinds by error). `com.ktf.kfc.GProgressBar` keeps the
  `setMaximum` / `setValue` 테일즈판타지 gives it.
- **An SK-VM Canvas is sixteen rows shorter than the display** (2026-11-28):
  2006독일축구 painted its menus on an uncleared white screen and nothing lined
  up. Its canvas takes `getHeight() + 16` for the height of the display, and so
  do 58 of the 90 SK-VM titles in the library (14 use `getHeight()` as it is, 18
  never ask): 프린세스메이커4 centres 240 rows in `(getHeight() + 16 - 240) / 2`,
  고래사냥2 and 매지컬프린세스 lay out from `getHeight() + 16`, 레스토랑타이쿤
  picks its artwork tree from it. The handset keeps the bottom sixteen rows for
  its soft keys, reports a Canvas without them, and still lets the Canvas draw on
  all of the display. `Canvas.getHeight()` returned the whole display, so these
  titles laid out for a display sixteen rows taller than the one they had:
  bottom rows fell off the screen and centred pictures sat eight rows low.
  `Display.getContentHeight` now takes the rows named by `wie.midp.softkeyBand`
  (set to 16 by `wie-skt`, absent elsewhere) off a Canvas that is neither full
  screen nor showing commands; the paint clip stays the whole display, and
  `XDisplay.width` / `height` / `height2` answer the screen's real size instead
  of a fixed 240x320. Over the 90 SK-VM titles the sweep status is unchanged
  (85 OK) and 61 titles draw differently: the last entry of 로디아전기's menu,
  the "no save data" line of 크레이지버스, the second line of 서울타이쿤's
  dialogue and the whole of 썸머스케치's are on screen now. The titles that
  never add the sixteen rows back (미니동화TING) leave them empty, as they did
  on the handset.
- **LGT exception delivery consumes the handler frame** (2026-11-28):
  서든어택포켓 (LGT) died at `Now Loading` with a memory fault at the end of the
  SVC stub region. Generated LGT code pops an exception-handler frame only when
  its `try` body completes; a catch path carries on without popping (it may push
  the next frame straight away) and a handler whose type test fails rethrows
  through the same import expecting the enclosing frame. The runtime kept the
  frame current after delivering to it, so a method that caught a
  `FileNotFoundException` and returned left its frame behind, and the caller's
  next exception was delivered to that dead frame's stack pointer and return
  address. Delivery now unlinks and frees the frame. 서든어택포켓 reaches its
  opening sequence, title, main menu and mission select; the 79-title LGT sweep
  is otherwise frame-identical (73 OK, unchanged) and its only logged fault is
  gone.
- **Text honours its vertical anchor** (2026-11-28): `Graphics.drawString`,
  `drawSubstring`, `drawChar` and `drawChars` placed the top of the text at `y`
  whatever the anchor said, so text drawn with `BOTTOM` or `BASELINE` sat a line
  too low: 부루마불2007 (KTF) drew its rule-setting values under their fields.
  The WIPI Graphics specification allows `TOP`, `BASELINE` and `BOTTOM` for
  text and its example places the same line with `y + getBaselinePosition()` for
  `BASELINE` and `y + getHeight()` for `BOTTOM`; the text now rises by those two
  amounts of the Graphics' font. Thirty-three titles' swept frames changed, each
  toward text sitting in the box drawn for it or text that had been below the
  screen coming into view: on KTF 부루마불2007 ×2, 금광을찾아서 (shop sign and item
  bar), 요구르팅 (speaker name), 대물낚시광2 (place name), 드래곤나이트2,
  2007루노베이스볼, 놈2, 도신노홍철맞고 and 메이플스토리 ×5 (the `Loading...` line);
  on LGT ezjava 바운티블루스 (chapter title), 팔콤영웅전설 EP1 (speaker name and
  dialogue), 엑스피드스노보드2006, 크레이지아케이드 BnB (soft key labels), 림오브팬텀
  and four more; on SK-VM 메이플스토리 ×4 (version and loading lines), MBC무한도전,
  신시티, 엑스피드스노보드, 크레이지버스 and 더팜1; 간호사타이쿤2 on LGT WIPI (version
  line). 드래곤나이트2 draws its first save slot with `BOTTOM` and its second with
  `TOP`, so its two lines are now further apart than before; that is what it asks
  for. Status counts are unchanged on all four libraries (KTF 310/321 OK, ezjava
  104/105, SK-VM 85/90, LGT 73/79).
- **A KTF native method answers in its thread context** (2026-11-28): 던파격투가편
  and 던전앤파이터 격투가 (KTF, one game in two builds) stayed on a white screen.
  Two things kept them there. Their native method bodies do not return their
  value in r0: they store it in the JVM thread context (the record the
  `ptr_current_jvm_thread_context` init parameter points at) — the value at
  `+0x28` and a type tag (2 for an `int`) at `+0x24` — and leave r0 to whatever
  it last held. The native-call container was filled from r0, so the delay
  their game loop asks its native side for came back as 11036 ms. The context
  record ended at `+0x24`, too, so the stores landed past the allocation. The
  record now has those words; the tag is cleared before a native body runs and
  the context's value goes into the container when the body set it, r0 and r1
  otherwise. Of the 321 KTF titles' images only these two have the idiom.
- **What a native method draws into the screen framebuffer shows on the Java
  display** (2026-11-28): the same two titles are Jlets whose Java `paint`
  clears the Graphics and then calls a native method that draws the whole frame
  with `MC_grp*` into the framebuffer of `MC_grpGetScreenFrameBuffer`, without
  `MC_grpFlushLcd`. On the handset that framebuffer and the Java screen are one
  LCD; here the display presents an image of its own, and the C framebuffer
  was only ever presented for a Clet. When a native method body returns having
  drawn into the screen framebuffer (the note `MC_grpRepaint` reads), and the
  display is one that presents (not a Clet's), the framebuffer is now drawn
  onto the display's image, which the paint in progress then presents. The
  whole framebuffer goes over the image: what Java drew earlier in the same
  paint is not kept under a partial C drawing (no other title's frames changed
  in the sweep). Both titles now show their logos, intro, title and save slots;
  KTF 308 to 310 of 321, every other KTF title's kept frames byte-identical,
  LGT 79 unchanged in status, no measurable CPU change on five C titles.
- **An opaque card hides the cards under it** (2026-11-28): `CardCanvas` asked
  every card on the stack to paint, bottom to top. The specification draws the
  cards under a card first only for a transparent one (`Card.bTrans`), so a card
  left under an opaque successor is never asked to paint. 광란의수족관! (KTF)
  frees its logo card's images and pushes the next card over it without popping
  the logo card; the logo card's paint then threw a NullPointerException on
  every repaint, and the error left the card on top unpainted — the title stayed
  on its last logo. Painting now starts at the topmost card that is not
  transparent and covers the clip. The title reaches its menu; KTF 321 and
  LGT 79 show no status worsening (the extra per-card queries shift a few KTF
  titles by a frame).
- **Not done: an annunciator does not take rows from `Display.getHeight`**
  (2026-11-28): 232 of the 321 KTF titles (and 17 of the 79 LGT ones) open
  with `new AnnunciatorComponent(false).show()`, and some carry 240x296 or
  176x202 art, so giving an opaque strip 24 (18) rows of the screen was tried
  three ways (height only; the paint clipped above the strip; cards covering
  up to the strip and the strip's rows cleared) and measured on both
  libraries. It is not an improvement: 180 KTF titles change, nearly all by
  losing their last 24 rows to a black band or by sitting at the top instead
  of centred, and none read as better. About 65 titles create their card
  before showing the strip and lay out for 320 rows, and titles that show it
  first still draw to row 319 (방탈출's copyright line, 게임빌프로야구2006's
  soft-key bar); 2007루노베이스볼 centres a 296-row card on the 320-row screen
  itself and 삼국장군전 resizes its card to 300 rows, so the titles expect a
  display that reports the whole screen. The one gain was 부루마불2007, which
  indexes a 32-entry table by height / 10 and throws six swallowed
  `ArrayIndexOutOfBoundsException`s at 320 without a visible fault.
  `AnnunciatorComponent` stays a stub; a handset whose strip takes rows would
  be a per-title setting, not the default.
- **The default time zone is Korea's** (2026-11-28): `TimeZone` knew only GMT
  and UTC, answered GMT for any other ID, and defaulted to GMT. 두뇌게임q (KTF)
  looks its zone up by ID, did not find one it knows, and passed `null` to
  `Calendar.getInstance` — a NullPointerException at the end of its
  registration, on "입력한 정보가 맞아? 1.응". RustJava now knows `JST` and `KST`
  (nine hours east) and takes the default zone from the `user.timezone`
  property, which the JVM is created with as `KST`: the handsets kept Korean
  time. The title goes on to its first training game. Calendar fields are
  therefore nine hours ahead of what they were for every Java title. A/B over
  the libraries, launched twice: KTF 321 no title worse (seventeen change
  their distinct-frame count by one or two), LGT 79, SK-VM 90 and LGT ez-java
  105 unchanged in status and depth; five LGT titles draw a different random
  pick on the same screens (놈3's blocks, 학교가는길's character).
- **A shown lwc shell draws and drives its components** (2026-11-28): the card
  of a shell only called the shell's own `paint`, so a shell that leaves the
  drawing to the SDK showed a black screen, and no component ever received a
  key. 두뇌게임q (KTF) builds its registration screen from a plain
  `ShellComponent` holding labels, text fields and a button; 미니고치 paints only
  a backdrop and leaves the children of its `com.ktf.kfc.GFormComponent` to the
  SDK. `net.wie.ShellCard` now does the SDK's part. A shell that does not draw
  itself gets a white page with its title and one row per component; over a
  shell that does, only the components placed with
  `GFormComponent.addComponent(c, x, y, w, h)` are drawn, where they were
  placed. Labels, text components (framed), buttons (their label, or their
  image) and `ChoiceText` (its selected string) are drawn, the focused one
  marked. UP/DOWN move the focus (`focusNotify`), digits and CLEAR edit a text
  component up to its `maxLength`, LEFT/RIGHT step a `ChoiceText`, and the
  select key on a button calls its `ActionListener` — `action` is declared
  public, because a title's listener lives in another package and would
  otherwise not override it. A shell with its own `keyNotify` still receives
  the keys itself. The text, image, bounds and listener of a component are
  kept in a static table on a wie class (`net.wie.ComponentState`) keyed by the
  component, so no platform class a title subclasses gains a field.
  `GFormComponent` now extends `FormComponent` as its documentation says (it
  was a shell), `FormComponent.setFocus(Component)` exists (미니고치 calls it
  from its listener), and `ChoiceText` keeps its strings and selection
  (`getAllText`, `getSelectedIndex`, `setSelectedIndex`). 미니고치 goes through
  its name form into the game, and 두뇌게임q through its registration steps to
  the confirmation question. KTF launched twice: 미니고치 goes from shallow to
  playing and no title is worse (306 to 307 of 321); LGT's shell titles
  (학교가는길 and the others) draw as before. Not done: Korean text entry (digits
  only), the SDK's own layout and scrolling, `ListComponent` and the other
  missing widgets.
- **PHONEMODEL answers a real handset** (2026-11-03): the C kernel reported
  "Emulator" and the Java HandsetProperty reported "", a model that matches no
  entry in the device tables titles carry. 삼국쟁패2 (KTF) took the no-match path
  — it read a carried-over save and called `MC_knlExit` before its menu — purely
  because of the model string; with a real model it does not read the save and
  reaches its opening. Both sides now answer `LG-KH1300` (a 240x320 KTF phone,
  the value the reference emulator reports). A whole-library A/B found no OK
  change on 321 KTF or 79 LGT titles (model gates a device-tuning branch, not
  running), and nine titles only shifted which splash or menu frame they were
  on; 삼국쟁패2, 놈3 and 지크 reach their content a little sooner.
- **A sealed Xce `MIDlet-Key` is re-issued for the emulated subscriber**
  (2026-11-03): the Xce SK-VM SDK's `SecureUtil` stores an MD5 of the buyer's
  phone number, the service id and a shared secret as `MIDlet-Key`, recomputes
  it from the running handset's number and calls `System.exit` when the two
  differ. An archive carries the original buyer's hash, which no emulated
  number can match, so five SK-VM titles drew "인증 되지 않은 컨텐츠입니다" and
  quit at once (visible only once the harness honoured the exit). The SK-VM
  loader rewrites `MIDlet-Key*` to the hash of the number this device reports
  (`011` + `01000000000` stripped, + the service id, + the secret), so the
  check passes for the emulated subscriber rather than the original one. Four
  (Chaos블레이드, 노리맥스영웅전, 테일즈판타지 SKVM, 스페셜포스) reach their
  menus and gameplay; 삼국지연의2 uses a different, title-specific key scheme
  (its own multi-field concatenation) and still exits, left alone rather than
  special-cased. A descriptor without the Xce fields is untouched, and a
  reconstruction that does not match a title's own fails closed. SK-VM 79 to 83
  of 90, none worse.
- **A directory `MC_fsMkDir` made can be stat'ed** (2026-11-03): 리얼싸커2009
  ×2 (KTF) makes `/shared` while it installs, stats it at once, and calls
  `MC_knlExit` when the stat says it is not there. The store is flat, so the
  directory is kept as an empty entry named with a trailing slash and the
  name-keyed stat (table 7 slot 5) answers it with size 0. Found once the
  headless harness stopped on an exit request as the app does: the title had
  been closing in the app at its install screen while the sweep showed it
  running on. KTF 16 s launched twice: both copies FAIL to OK, nothing else
  changes.
- **LGT `MC_knlExit` is slot 0x68, 0x6b is `MC_knlGetParentProgramID`;
  `MEDIADEVICES` answers** (2026-11-03): the LGT kernel block runs in the
  specification's order from printk at 0x64 (printk, sprintk, getExecNames,
  execute, exit, programStop, getCurProgramID at 0x6a, getParentProgramID,
  …, getProgramName at 0x6f, which this table already had where that counts
  them). 0x68 was an unnamed stub, so 리듬스타2's `exit(0)` after its notices
  was ignored 228 times and it ran on into a white screen, and a title asking
  for its parent program would have been ended. `MC_knlGetSystemProperty`
  answers `MEDIADEVICES` with `audio/x-smaf`, the one format its media layer
  plays, instead of M_E_INVALID (리듬스타2 reads it beside PHONEMODEL). No sweep change: the
  headless harness does not stop on an exit request yet.
- **A file exists from the open that creates it; LGT 0x195 is
  `MC_fsFileAttribute`** (2026-11-03): 바이오크로니클 (LGT) quit before its
  title with "데이터 저장 실패로 게임을 종료합니다". It opens each save
  read-write (flag 8) and asks its attribute at once; the open created nothing
  until the first write, and slot 0x195 was served as a record list that
  writes nothing for a file without records, so the title read a stack word as
  the size (22 MB, then 1.2 GB) and gave up. Every open but read-only (1) now
  creates the file (the specification's flags: 1 read, 2 write and append,
  4 write and truncate, 8 read-write), and 0x195 writes `MH_FileInfo` — three
  words, the size in the third — for any file that exists, zero bytes
  included, and M_E_NOENT for one that does not. Result: 바이오크로니클 logo,
  title, menu and story (4 to 35 distinct frames); KTF 302, LGT 77 and SK-VM 84
  identical frame for frame otherwise.
- **A keyed BMP's index is the low byte of `biClrImportant`; KTF `MC_knlFree`
  ignores a handle it did not give out** (2026-11-03): Com2us's
  `Annunciator.bmp` (28 KTF and 2 LGT titles) sets `bfReserved1 = 1` and
  `biClrImportant = 304`, past its 256-entry palette, so the key was dropped
  and the signal and battery icons stood in pink boxes; index 48 is that
  pink. LGT 판타지포에버3 and 블레이드마스터3 carry the same value in the
  BMPs of their resource packs, and their whole backdrops and every sprite's
  surround were magenta. Taking the low byte was tried on 2026-10-29 and
  dropped because 컴투스_맞고_2006 failed reading address 0x720065; that was not
  the mask: the title frees a sound buffer once it has handed it to a clip and
  again with the clip's record, by then reused, and the second time it frees
  a "handle" that is UTF-16 text. The new mask only moved the heap under it.
  `MC_knlFree` (KTF's WIPI-C context) now frees only a handle that points at
  itself plus four and whose block is allocated, and warns and ignores
  anything else, as a handle-based handset allocator would. Result: KTF 302
  of 321 and LGT 77 of 79 and SK-VM 84 of 90 unchanged in status; the 28 KTF
  titles differ only in the top 24 rows (the icons), LGT 판타지포에버3 ×2 and
  블레이드마스터3 lose their magenta.
- **lwc members a title stopped on, and a new surface starts black** (2026-11-03):
  강호동맞고2 stopped on `Component.setEventListener` and 마스터오브소드2-작은화면 on
  `Component.setBackground`, then `setForeground`, `lwc/ProgressComponent` and
  `ContainerComponent.removeAllComponents` (reached through its shell). The
  three Component setters are taken and dropped (components send no events and
  are not painted yet), `removeAllComponents` empties the child list, and
  `ProgressComponent(boolean, int)` keeps a value from 0 to its maximum in whole
  steps (`setMaxValue` and `setStep` refuse a non-positive maximum or a step
  outside 1..maximum with IllegalArgumentException). **The Component vtable
  sensitivity recorded on 2026-10-28 is gone**: with three more methods on
  Component, 프리스타일_어택's second launch is unchanged — that fault was the
  collector freeing objects only an ARM register or stack held (fixed by the
  KTF guest root scan), which a different class layout had moved under it.
  `FrameBuffer::new` (screen and offscreen surfaces of the WIPI-C runtime) now
  zeroes its pixels: the heap returns whatever a freed block held, and
  테트리스2006's screen showed a freed resource as noise for the whole run (it
  is black now; the title still draws nothing on it, which is open — its own
  blitter writes somewhere this side does not present). KTF `java_throw` logs
  the calling guest address. Result: KTF 16 s launched twice 300 to **302** of
  321 (강호동맞고2 title·menu·story, 마스터오브소드2-작은화면 story intro), none
  worse; LGT 77 of 79 and SK-VM 84 of 90 identical frame for frame; five KTF
  titles differ only in animation timing.
- **`InputStreamReader.read(char[], off, len)` fills the request** (2026-10-29,
  RustJava c320364): it decoded one 10-byte chunk and returned the few
  characters that made, which the Java contract allows but no handset did:
  their readers keep reading until the request is filled or the input ends.
  Titles read a whole text resource with one `read(buf, 0, available)` and
  never loop. 장금이의 꿈 got 6 of a scenario's 127 characters, so its
  dialogue box stayed empty and every paint threw an
  ArrayIndexOutOfBoundsException; 루빅스큐브 parsed an empty number and sat on
  its mode menu; 현영맞고 2006 cut a string at a missing separator in its key
  handler and never left its menu. The reader now keeps decoding while input
  is available (upstream RustJava 48a997a does the same) and holds an EUC-KR
  lead byte back only when its trail byte has not arrived (the old check held
  back any chunk ending in a byte of 0x81 or more, which a trail byte can be,
  and so split pairs: 하베스트타이쿤's dialogue showed broken glyphs). All of
  them now go on to their story, mode choice and how-to-play text, LGT 현영맞고
  2006 from its menu to a game of go-stop, 하베스트타이쿤 shows clean text. The
  other 316 KTF and 78 LGT titles and all 90 SK-VM titles keep their state
  (SK-VM 미니고치 only shifts a frame on its name form).
- **`Graphics.getPixels`/`setPixels`/`getRGBPixels` read and write the target**
  (2026-10-29): the three were stubs. `getRGBPixels` now copies the target's
  colours out as `0xAARRGGBB` (`bpl` ints apart), `getPixels` as the handset's
  16-bit RGB565 little-endian (`bytes_per_line` apart) and `setPixels` draws
  such bytes back through the same path as `setRGBPixels`, all in the
  translated coordinates the other draws use. 던파 격투가편 reads one pixel back
  after filling the screen white (a format probe); it still shows nothing
  after it, so something else holds that title. 다크슬레이어2 gains the
  caption over its opening banner; nothing else in KTF or LGT changes.
- **KTF `throw e`: the init callbacks' slot 2 throws an object** (2026-10-29):
  the client's init stores the fifth argument, the platform's callback table,
  and calls into it for the runtime's own needs: slot 1 throws by class name
  (the NullPointerException a null check raises), slot 2 was left zero.
  맞고삼국대전 builds a `new Exception()` and hands it to slot 2 through a
  jump, which died as "jump native address is null"; 주타이쿤2's thread did
  the same and the title sat still. Slot 2 now throws the object it is given
  (a null is a NullPointerException) through the same handler search as every
  other throw (wfeature's `throwAOTExceptionObject` reads the slot the same
  way). Both titles play.
- **KTF collections see what the guest's registers and stacks hold** (2026-10-29):
  the collector runs after every MIDP paint and every resource read, and its
  roots were the Java frames, statics and global references — none of which
  sees an object that compiled code keeps only in an ARM register or on an ARM
  stack. 박정석_영웅탄생 built a card, kept it on the stack while a paint ran,
  lost it to the collection, and called into the `char[]` that took its place
  (a fault reading address 0x16); 2006월드올림픽's "field of 0xa" fault was the
  same use after free. The LGT runtime already scanned guest stacks; KTF now
  does the same: every saved register of every thread (and of suspended
  callers and the live context) and every word of every thread stack, plus a
  16 KB window above a stack pointer that lies outside every known stack (the
  stack the emulator itself runs guest code on, which is where that card
  was), is a root when it points at an allocated object whose class record
  reads as a class. Also: an array class now carries java/lang/Object's vtable
  — a zero one faulted a virtual call made on an array. The three titles go
  from FAIL/STUCK to playing.
- **KTF kernel slot 36 is `MC_knlGetDLLInterface`; the user-memory library**
  (2026-10-29): 액션히어로3D died on the unimplemented `MC_knlReserved4`. Its
  call site passes a name (`"MXUserMemInterf"`), -1 twice for "any version"
  and two null out-pointers, and immediately calls the first entry of the
  table it gets back with a buffer of its own and 0x14400 — wfeature's
  `wipic_usermem.go` reads the same library the same way: create(pool, size),
  alloc(pool, size), free(pool, block). The slot now answers that name with a
  three-entry table (and the version 1.0 through non-null out-pointers) and
  any other name with null. The library keeps its bookkeeping in the caller's
  buffer — its size and the next free offset in the first two words — and cuts
  4-byte-aligned blocks in order; a free gives nothing back (the title
  re-creates the pool instead). The title goes from its logo to the 3D fight.
- **KTF draws leave an unmasked image's magenta out** (2026-10-29): three
  titles drew magenta boxes around what they cut out of a magenta backdrop no
  header declares — 컴투스포춘골프3D's 8-bit BMPs, 럭키당구's palette PNG glyphs
  without a `tRNS` (its dialogue highlights), and the bitmaps 헬싱 builds from
  its own `HZ04` format — all through `MC_grpDrawImage`. A KTF draw of an image
  that has no mask now leaves RGB565 `0xf81f` out. Making the key a mask on the
  image record instead turned 폴라폴리2007 (it blits for itself and branches on
  the mask handle) from OK to three frames, so the record is left as decoded.
  Not done: the `Annunciator.bmp` 28 KTF archives share sets `bfReserved1` but
  names index 304 of a 256-entry palette; read by its low byte (48, the pink
  in its corner) it would clear the boxes around the signal and battery icons,
  but the mask that gives it took 컴투스_맞고_2006 from OK to a host-side read
  of a clobbered mask record (address 0x720065).
- **KTF: the client's compiled class wins over a class file of the same name**
  (2026-10-29): 셔터-영혼의울림, 헬싱 and 삼국지 영걸전 ship the bytecode of
  the SDK's `Clet` bridge (`Clet`, `Clet$CletCard`: a Jlet whose
  start/pause/resume/destroy/paint/input methods are native) beside a
  client.bin that carries the same classes compiled. The class loader asks its
  parent first, the jar answered with the bytecode, and the first look at its
  raw class record was a host panic. The emulator now lists the jar's class
  files (no other KTF archive in the corpus has any) and has the class loader
  register the client's compiled copy of each before the title starts; the
  raw-record lookup reports a class that is not the client's instead of
  panicking. All three start. A first attempt overrode `loadClass` instead:
  one more method on the loader's class record and a resource lookup per class
  load moved the guest heap enough to change the frames of 86 other titles
  (none for the worse, but none for a reason), which is why the fix touches
  nothing a title without class files runs.
- **KTF table 7 slot 11 is `MC_fsTotalSpace()`** (2026-10-29): it was read as a
  record-size query on a handle and answered -25 to the no-argument call, so
  셔터-영혼의울림 said "저장공간이 부족 합니다" over its title and never started.
  It now answers the application's storage limit (the free space at slot 12
  is that limit less what is used).
- **A database a KTF title ships is its database** (2026-10-29): twenty KTF
  archives carry `P/<name>.idx` + `P/<name>.db`, the handset's own database
  files: the index is the magic `qtpdb`, the record size and the record count
  (big-endian words at 5 and 9), then a last id and a creation time; the data
  file is the records back to back from id 1 (the size always equals size ×
  count). Titles open them through `org.kwis.msp.db.DataBase.openDataBase`
  without `create`, and wie answered `DataBaseException`, which five of them
  read as "the downloadable data is missing" and stopped on their
  extra-download notice (다이어트타이쿤 ×2, 블레이드마스터2, 열혈교사전설2,
  판타지포에버2). The first open of a name that has no store yet now seeds it
  from those files. One index in the corpus is not `qtpdb` (열혈교사전설2's
  `school0.idx` has `ffff` over its version byte, beside a clean `.bak`, and
  holds a zeroed save); it is left alone. KTF launched twice 286 to 291 of
  321; six titles that already played now start with the archive's saved
  games available (월드크래프트's save slots, 피자타이쿤's day 5), as the handset
  the archive came from had them.
- **An lwc shell is shown on a card of its own** (2026-10-29):
  `ShellComponent.show`/`hide`/`serviceRepaints`/`isShown` and
  `Component.repaint` were stubs, so a title whose screens are shells drew
  nothing (LGT 학교가는길: 385 repaints of a black screen). The specification
  links a shell to an lcdui `Card` that passes it the card's events; `show`
  now pushes a `net.wie.ShellCard` that has the shell draw itself (its own
  `paint(Graphics)` override, which is what that title's SDK called it, or
  the specification's `paintContent`) and hands it `keyNotify`/`showNotify`;
  `repaint` on a shown shell repaints that card. The card of each shell is kept
  in a static table on the wie class, so no platform class gains a method or a
  field (KTF titles are sensitive to both). Children are not drawn or laid out
  (drawn since 2026-11-28, see above).
  The title then reached its `TimerTask` replacement, which calls `cancel()`
  through vtable slot 11 of its own `TimerTask` subclass (`run` sits in slot
  10): the LGT ABI table now pins `TimerTask` run/cancel/scheduledExecutionTime
  at 10/11/12. 학교가는길 goes through its logo, title, school scene and
  character selection.
- **WIPI-C lists records in ascending id order** (2026-10-29): the record
  repositories answer in storage order, which on the CLI and mobile hosts is a
  directory read (9, 11, 7, 6, 1, 10, … on macOS), and `MC_dbListRecords`,
  `MC_dbListRecordInfo` and the record-size lookup passed it on. 컴투스포춘골프3D
  lists its twelve records and reads the sixth entry as its settings record
  (record 6); it got an empty slot, took its character number 0 - 1 = 255
  past its model-name table and dereferenced the failed resource load.
  The lists are now sorted (the MIDP `RecordEnumerationImpl` already was).
  Launched twice, the title reaches its title screen, character selection,
  mission briefing and the 3D course. Open there: its 8-bit BMPs carry a
  magenta backdrop that is drawn (no header key; the title's own `0xf81f`
  constants are blend masks, not a colour key).
- **LGT `0x6a` is `MC_knlGetCurProgramID` and `0xee` is `MC_grpPostEvent`**
  (2026-10-29): both were unnamed stubs. 게임빌2010프로야구 posts itself event
  `0xa600` from its first paint through the pair; the event now reaches the
  clet's `handleCletEvent` through the shared `MC_grpPostEvent`. The title still
  painted nothing after it, and that was not the event (2026-11-28): its handler
  for `0xa600` is an empty method; the frames come from a 50 ms `MC_knlSetTimer`
  the title arms at the end of start-up, unless its error flag is set. The
  archive carries the handset's first-run files (`P/game_*.sav`, `P/audio.adt`),
  each holding the subscriber number of the handset it was taken from; the save
  loader compares that with `PHONENUMBER`, sets the error flag and never arms
  the timer, and the authentication record alone ends in "인증에 실패하였습니다"
  and `MC_knlExit`. Without them the title takes its first-run path (server
  connection attempt, then title, menu and team selection). Like 티어즈오브메탈's
  save below this is a handset leftover, not the emulator's to fix: the host
  drops the files (wie-mobile `HANDSET_FILES`, the manifest's `strip` column).
  영웅서기4's "no frame after 16 s" in the same sweep is the virtual clock: its
  loading takes 18 virtual seconds (1 ms per clock read) and under a second on
  the real clock.
- **LGT modules are entered where their `.raptor` record says** (2026-10-29):
  the toolchain writes the entry a second time in the `.raptor` section (magic
  `RAPT`, then at +12 the entry as an offset from the image base with the
  Thumb bit set). In 78 of the 79 LGT modules it equals the ELF header's
  entry; in SD한국전쟁 the header names `0x1000`, the module's Jlet
  registration routine, which reads a block the platform has not filled, so
  the module returned without an init struct and the loader read address 0.
  The `.raptor` entry (`0x3baec`) is the usual start that stores the init
  struct, and is now used when it names an address inside code. The title
  reaches its notice, logo, title menu and the opening story. (wfeature's
  lgt.md "A module whose ELF header names the wrong entry" reached the same
  reading.)
- **LGT: a null framebuffer is nothing to destroy either** (2026-10-29): the
  LGT `MC_grpDestroyOffScreenFrameBuffer` read whatever it was handed as an
  off-screen record, and 메탈슬러그 서바이벌 calls it with null before its first
  frame. Null is now a no-op, as on KTF, and a handle that is not an off-screen
  framebuffer (the screen, an image) is logged and left alone. The title goes
  on through its logos, menu and opening story. LGT launched twice 74 to 75 of
  79, the other 78 unchanged.
- **LGT screen memory runs 24 rows past the visible screen; a collected
  object that cannot be freed is leaked** (2026-10-29): KBO프로야구2009 and
  알바타이쿤2 both wrote exactly 24 rows (11,520 bytes) past the end of the
  240×320 screen buffer, measured by filling the memory after it with a
  sentinel: they take the raw screen pointer to sit an annunciator strip above
  the visible top (wfeature found the same `+= 0x18` in another title, while
  titles of the same series write from row 0). The next heap block's header
  was there, so the allocator was corrupted: headers of `0xffffffff` pixels,
  double frees, a garbage `LGT WIPIC SVC id 2000`, and a host panic when the
  collector freed an array whose storage pointer the overrun had overwritten.
  The screen allocation now carries 24 trailing rows that are not presented,
  and a collected LGT object or array that cannot be freed is logged and
  leaked instead of panicking. Both titles play, drawn 24 rows lower than on
  the handset (presenting from row 24 for such titles is open). Result: LGT
  launched twice 72 to 74 of 79, other titles' kept frames identical.
- **KTF draws honour the graphics context's clip** (2026-10-29): every KTF
  `MC_grp*` draw built its own rectangle and ignored the context's clip, so a
  title that clips one cell out of a sprite sheet painted the whole sheet.
  짜요짜요타이쿤3 (both copies) first died on `MC_grpSetContext(ClipIdx, NULL)`,
  the call it uses to reset its clip before a frame, read as an array at
  address 0; with the null clearing the field, its splash logo smeared and its
  menus filled with neighbouring cells. A null clip or origin now clears the
  field, and every draw (`PutPixel`, `DrawLine`, `DrawRect`, `FillRect`,
  `DrawArc`, `FillArc`, `DrawImage`, `CopyArea`, `CopyFrameBuffer`,
  `DrawString`, `SetRGBPixels`) intersects its rectangle with the clip:
  [left, top, right, bottom] in 16-bit fields, right and bottom outside, an
  empty one meaning "no clip" (what `MC_grpInitContext` leaves). Result: KTF
  16 s launched twice 283 to 285 of 321 (짜요짜요타이쿤3 ×2). Comparing kept
  frames by hash, four other titles changed and all for the better or not
  visibly: 게임팩25's title art now stays inside its handheld frame,
  메이플스토리 도적편 shows "LV 1" instead of its whole digit sheet, 데몬헌터 and
  에픽크로니클PE differ in a few pixels.
- **KTF `MC_GrpImage` names its framebuffers, and they are RGB565 with an
  alpha mask** (2026-10-29): the record began with an inlined framebuffer, so
  the image handle doubled as a framebuffer handle. The specification's record
  holds two framebuffer *handles*, pixels then mask, and a title reading an
  image through the handset's macros follows word zero to a framebuffer record
  and switches on its depth field (`(bpp << 24) >> 27`): 폴라폴리2007 read the
  width (74) as that handle and faulted at 0x48. With the record fixed, its
  blitter showed the next assumption: an image is the screen's depth (it
  writes at the source's stride into the 16-bit screen), it skips 0xF81F, and
  with a mask it blends `src + (dst - src) * (255 - mask) / 255`. Images are
  now RGB565 in `img` and, when the encoding has transparency, one alpha byte
  per pixel in `mask` (bpp 8, 255 opaque); `MC_grpDrawImage` composes the two,
  `MC_grpGetImageFrameBuffer` answers `img`, `MC_grpDestroyImage` frees both
  surfaces with the record, and `MC_grpDecodeNextImage` answers
  `MC_GRP_IMAGE_DONE` instead of a stub's 0. LGT and KTF share the conversion
  (`Rgb565Image`). Result: KTF 16 s launched twice 282 to 283 of 321
  (폴라폴리2007 plays to its tutorial; 크로이센1.04 paints instead of nothing and,
  on the real clock, reaches its field), no other title's frames changed; LGT
  72 of 79 identical.
- **LGT images are RGB565, and `MC_grpDecodeNextImage`** (2026-10-29):
  크로이센 (LGT) decodes its 71 sprites with `MC_grpCreateImage`, asks slot
  0xeb after each, then blits them itself: it takes the image's framebuffer
  (`MC_grpGetImageFrameBuffer`) and its raw pointer and copies words, the
  pointer, width and height being all it asks for. wie kept images in the
  decoder's 32-bit ARGB while reporting 16 bpp, so every sprite came out as
  noise. Images are now the handset's RGB565 (a transparent pixel keeping its
  own colour, which is what a blitter like that keys on), and the encoding's
  alpha follows the pixels in the same allocation, one byte per pixel, read
  only by the platform's own `MC_grpDrawImage`. `MC_grpCopyFrameBuffer` copies
  pixels as they are: an off-screen framebuffer is marked as owning its
  backing the way an image is, and reading an alpha plane behind one (a first
  attempt did) turned a dozen titles' screens to noise. 메이플스토리 도적편,
  일지매영웅전기2 and 무한신맞고2009 had the same noise in their art and now
  draw it. Slot 0xeb was a stub answering 0; it is
  `MC_grpDecodeNextImage`, which answers `MC_GRP_IMAGE_DONE` (1) for an image
  (everything decodes in one pass) and `M_E_BADFORMAT` otherwise (wfeature has
  the same reading). 크로이센 paces itself on the wall clock: on the virtual
  clock a 40 s run stays on its loading screen, on the real clock it reaches
  the title, new game and character selection. Result: LGT launched twice 72 of
  79 unchanged, with only those four titles' frames different; KTF untouched.
- **Null clip data, a jar not named after the AID, container children**
  (2026-10-28): 절묘한타이밍 builds a `Clip(String, byte[])` from a null array
  in its own error path and the host panicked on the array's length; the
  title now gets the `NullPointerException`. 박정석_영웅탄생's hand-repacked
  archive carries its jar as `010100D5.jar` under AID 01035248, so `<AID>.jar`
  was a `FileNotFoundException` at launch; an archive with no such jar but one
  jar loads that one (it then faults where the other copy of the title does).
  `ContainerComponent` keeps the children added to it, in a static table keyed
  by the container rather than an instance field (titles subclass containers),
  and answers `getComponent` / `getComponentCount`; 마스터오브소드2-작은화면
  reads its form back and now stops at `Component.setBackground`, which cannot
  be added while Component's vtable must keep its size (see the kfc entry).
  Result: KTF 16 s launched twice 281 to 282 of 321 (절묘한타이밍; 박정석_영웅탄생 (2)
  from a failed load to the fault its other copy has), none worse; LGT 70 of 79 identical.
- **KTF widget toolkit, listeners, `instanceof`, mutable images, play events**
  (2026-10-28): 강호동맞고2 could not load `com/ktf/kfc/GTextField` and then
  `Component.setEventListener`; 미니고치 wanted `lwc/ButtonComponent`,
  `ShellComponent.layout` and `isShown`; 생과일타이쿤파이널 stopped on
  `InputMethodHandler.setInputMethodListener`. The vendor toolkit now has
  `GMsgBox`, `GFormComponent`, `GTextField`, `GTextListener`, `ChoiceText`,
  `GMenuBar` and `GProgressBar` beside the `GForm` family (four KTF titles link
  `com/ktf/kfc`: 강호동맞고2, 미니게임패밀리, 미니고치, 테일즈판타지), and the
  listeners are taken and dropped (nothing raises widget events yet). **Adding
  `setEventListener` to `lwc/Component` itself is not possible as things stand**:
  with one more method on Component, 프리스타일_어택's second launch (saved
  settings present) enters its own lazy method resolver twice for
  `Thread.sleep` and faults reading a name table with the resolved pointer as
  an index; every other change of this set is innocent (bisected build by
  build). The KTF client is sensitive to the platform class's vtable size in a
  way not yet understood (a constant slot in the title, or a class-pointer
  hash), so 강호동맞고2 stays at that lookup and the subclassable platform
  classes keep no instance fields of their own either (the clip's PlayListener
  lives on its `net.wie.SmafPlayer`). `java_check_type` (the client's
  instanceof/checkcast) answered 1 whenever its third argument was non-zero
  (2006월드올림픽 passes 0xd4 on every call); it now answers from the JVM's
  subtyping, null being false. (`Image.createImage(int, int)` starting opaque
  white, as MIDP says, was tried and dropped: 고래사냥2 and 미니고치 on SK-VM
  draw over a fresh mutable image and expect what they did not draw to stay
  transparent black, so their dialogs came out as white boxes.) `Clip.setListener` kept
  nothing: a title's `PlayListener.playUpdate(Clip, int, int)` is now told
  `END_OF_DATA` (1) when a clip played once has run its SMAF length
  (`SmafPlayer.getDuration` answers the sequence length in microseconds instead
  of -1), from the system event queue (an Alert's timeout goes the same way): not
  from inside play or stop, which a handler commonly calls, and not from a
  Java timer thread, which raced 트랜스포머's own loading thread on its second
  launch. The event holds the clip past any Java reference, so the clip
  sits in a static `Vector` on `Player` until the event fires: without that
  root the collector reclaimed it and twenty-five KTF titles died with
  `NoSuchFieldError: java/lang/String.player` when the event read the reused
  object. 49 titles in the library name `PlayListener`. 월드장기체스
  (LGT) still stops on the first frame of its publisher intro with its loop
  running (open: it reads a 15-character system property every tick). Result
  against 00da45e0: KTF 16 s launched twice 280 to 281 of 321 (생과일타이쿤파이널),
  none worse; LGT WIPI launched twice 70 of 79 identical; SK-VM 84 of 90
  identical; ez-java 104 of 105 identical.
- **Deleted packaged files stayed deleted only until the next run** (2026-10-28):
  a database or file that exists only in the archive (a jar resource, or
  `P/<name>`) is seeded into the store on first open, and a deletion removed the
  seeded copy but not the archive's, so the next run was the first run again.
  이노티아연대기2 ships the handset's own `cert.c2s` (23 bytes, sealed to that
  subscriber), reads it, deletes it and exits with "인증오류 3001"; only without
  the file does the next launch ask "인증서를 받으시겠습니까?" and, on 예
  (LEFT then OK — 아니오 is the default), try `MC_netConnect`, fail, stamp an
  offline `tcert.c2s` (28 bytes, with `TIMEZONE`) and go on to character
  creation. The blog the archive came from says as much ("재실행하시고 인증서
  받기 '예'"). `MC_dbDeleteDataBase` of a packaged name now records it in a
  ledger database (`.wie-removed`, one name per line, in the title's own
  repository so clearing the title's data clears it) and the packaged readers
  skip ledgered names; deleting a packaged name that was never opened succeeds
  too. The kernel answers `TIMEZONE` ("GMT+09:00"), `MAXRSSILEVEL`,
  `MAXBATTLEVEL`, `VOLUMELEVEL` (5), `VIBRATORLEVEL` (0) and `ESN` as well.
  The other kind of handset leftover — 티어즈오브메탈's `P/res/save.sav`, a
  dump of in-memory save structs with heap pointers the title follows — is not
  the emulator's to fix: the host drops it when it opens the archive
  (wie-mobile `HANDSET_FILES`, the library manifest's `strip` column).
- **Memory figures** (2026-10-15): `MC_knlGetTotalMemory` / `MC_knlGetFreeMemory`
  answered a hard-coded 1 MB each. 53 KTF and 31 LGT titles ask, and
  블레이드마스터3 asks thirteen times at start and refuses to run ("메모리 부족 …
  단말기를 리셋"). The kernel now reports a handset-sized 16 MB heap and, as
  free, that less what the guest actually holds (`Allocator::used_size`: in-use
  blocks of the list half, cleared bits of the bucket half, through
  `WIPICContext::used_memory`) — wfeature's shape, with its 16 MB ceiling.
  RustJava's `Runtime.totalMemory` / `freeMemory` (which the JVM cannot
  measure) answer 16 MB and 12 MB instead of 1 MB. The KTF storage budget that
  `MC_dbListDataBases` reports against is 4 MB instead of 1 MB: 이노티아연대기2
  ships 2.1 MB of packaged data and showed "메모리에러". Result: KTF 261 to 262 of 321 (드래곤로드 starts; 이노티아연대기2 ×2 go from "메모리에러" to an install bar that stalls on an open with mode 8, an open mode this implementation does not know), none worse; LGT WIPI, launched twice (`RUNS=2`), 68 of 79 (블레이드마스터3 plays on its second launch), none worse.
- **`MC_knlSprintk` formats** (2026-10-15): `%i` was not a specifier the
  kernel's sprintf knew, so sega미니게임6's `"ch0%i.mbac"` stayed literal, the
  resource lookup answered -12 and the title dereferenced a null resource
  ("memory fault accessing 0x0"). The formatter now takes `%i`, a precision
  (`%.3d` least digits, `%.2f`, `%.5s`), `%f` (a double in two words) and
  `%X`; 데몬헌터 (KTF and LGT) used a `%.` form too. With the name right,
  sega미니게임6 no longer faults but sits on a white screen (open). Result: KTF
  262 of 321 unchanged (sega미니게임6 FAIL to STUCK), none worse; LGT launched
  twice 68 of 79, identical.
- **KTF table 7 slot 7 is `MC_fsRename(old, new, mode)`** (2026-10-15), the
  specification's `MC_fs*` order between remove (6) and mkdir (8). wie had it
  as "list records"; 리얼싸커2009 calls it with a name it built on its stack and
  a packaged name while installing its data and reported "Data 인스톨에
  실패했습니다" on the -25 it got for a non-handle. The slot now renames (every
  record copied to the new name, the old one deleted) when its first argument
  is not a handle this runtime issued, and lists records when it is. Result:
  리얼싸커2009 ×2 pass their install (18 `lo.zNN` resources copied into
  `lo.dsk`, 1.7 MB) and stop at `MC_grpEncodeImage`, the next entry.
- **`MC_grpEncodeImage` and `Graphics.encodeImage`** (2026-10-15):
  `MC_grpEncodeImage(framebuffer, x, y, w, h, *len)` answers a region of a
  framebuffer as uncompressed 24-bit BMP bytes in a buffer the caller owns and
  frees with `MC_knlFree` (the specification says the bytes come from
  `MC_knlCalloc`; wfeature and aram-core agree), clipped to the framebuffer; an
  empty region answers 0 with a length of 0. `org.kwis.msp.lcdui.Graphics
  .encodeImage(x, y, w, h)` is the same encoder over the Graphics' target,
  translated, and answers null for a region it cannot encode (the
  specification's answer as wfeature reads it); it used to answer a BMP header
  with no pixels. The encoder, `wie_backend::canvas::encode_bmp`, writes what
  `decode_image` reads, which is how a title uses it: it keeps the bytes and
  hands them back to image creation. Result: 마스터오브소드3 ×2 play their intro
  story (FAIL to OK), 리얼싸커2009 ×2 reach the Gameloft splash; KTF 262 to 266
  of 321, none worse; LGT launched twice 68 of 79, identical.
- **KTF file names are paths, and jar resources are not files** (2026-10-15).
  The 31-byte name limit is the WIPI record database's (its 32-byte field) and
  applies only there now; KTF's table 7 (`MC_fsOpen`) takes names up to 255
  bytes, which 리얼싸커2009 needs for `/recordStore/rms_KOR_RMS_DATA.sav` (33
  bytes: the limit refused it, and the handle's 32-byte name field then
  overflowed into a host panic). What a KTF file starts from is a file the
  archive ships beside the jar (`P/<name>`), never a jar resource of the same
  name — wfeature's `guestFile` reads the outer archive only. 이노티아연대기2
  installs itself by reading each `*.dat` resource, inflating it and writing
  the result to a file of the same name after a seek to the end, so a file
  seeded with the resource's bytes came out as the compressed copy with the
  inflated one appended, and the title sat on its install bar (not the mode-8
  open the previous entry suspected; mode 8 is an ordinary open here and in
  wfeature). And a missing KTF file opened for reading (mode 1) is M_E_NOENT,
  as in wfeature: the rule that opened it as an empty file was for 데몬헌터's
  Config.dat, which its archive ships in `P/` and the packaged lookup serves,
  while 이노티아연대기2 opens `i_pack.dat` in mode 1 before installing and
  parsed an empty file's header as a pack (fault at address 0). Result: KTF
  266 to 273 of 321, none worse — 이노티아연대기2 ×2 install and reach the
  Com2uS splash and rating screen, 럭키당구, 미니게임천국4 and 붕어빵타이쿤3 ×3
  (speed check, tips, in-game) start; 데몬헌터 unchanged.
- **`MC_knlGetAccessLevel` and `MC_knlGetExecNames`** (2026-10-15): the access
  level is a bitmask of API groups and every group is granted (0xff) — a title
  reads it at startup and requires `& 0xbc`, so withholding a bit ends the game
  before any call could be refused (wfeature's reasoning). `MC_knlGetExecNames
  (program, version, vendor, out, out_len)` lists the one installed program as
  `<AID>\t<AID>\t000` and answers 1; 0 when asked about another program, -18
  for a short buffer. The layout is wfeature's reconstruction from the only
  caller: it reads the last 21 characters and requires an eight-character
  token twice, nine apart, keeping it as the program's identity. 이노티아연대기2
  asks both after its install (fatal "Unimplemented" otherwise, 19 frames in)
  and then shows its own "인증오류 (오류번호:3001)": its packaged `cert.c2s`
  is a certificate sealed to the subscriber number of the handset that first
  downloaded it (wfeature `docs/ktf.md`, "The certificate behind it"; wfeature
  re-seals one with a deliberate `provision` command). That is a decision for
  the user, not a platform answer. KTF 273 of 321 unchanged, none worse.
- **Under the virtual clock 리얼싸커2009 loads forever** (2026-10-15): with
  `WIE_VCLOCK=1` the title sits on its Gameloft splash with a spinner, reading
  one chunk of its `lo.dsk` every couple of virtual seconds; on the real clock
  it loads in ten seconds and reaches its title and team selection. Its native
  per-tick loop reads the clock five times and re-arms a 20 ms timer, so a
  clock that advances 1 ms per call paces it differently. Open, and a caution
  when reading sweep results for a title that paces work by wall time. (Table
  13 — wie's `Interface12`, three slots — is not the cause: its slot 1 is
  called once per tick between graphics slots 10 and 21 at 0x10a212 and the
  answer is discarded.)
- **A null or screen framebuffer is nothing to destroy** (2026-10-15):
  `MC_grpDestroyOffScreenFrameBuffer` dereferenced whatever it was handed, and
  컴투스포춘골프3D hands it null when its five-second notice ends ("Invalid
  memory access; address: 4" before any frame). Null and the screen's own
  framebuffer are now no-ops (the specification says so of the screen), and a
  record that is destroyed gives back its pixel buffer with it, which
  `MC_knlGetFreeMemory` counts. What the title then shows is "첫 실행시 메모리
  최적화를 위해 게임을 종료 합니다. 다시 실행해 주세요" and `MC_knlExit`: a
  first-launch exit like the LGT ones, so a 16 s single launch stays FAIL ("no
  frame painted"); launched twice it reads its record database and faults in
  its 3D model loader (a resource name table entry it never filled; open).
  KTF 273 of 321 unchanged, none worse.
- **A guest memory fault now logs the registers** (2026-10-15): the ARM core's
  "memory fault accessing" line carries `sp` and `r0-r12`, the way the
  "jump to unmapped pc" line already did. A fault that reaches the Java
  `EventQueue` has lost that context by then (the dump there is all zero), so
  this line is where the faulting state is. It is what showed 2006월드올림픽
  faulting on an object that was the integer 0xa — its `java_jump_3` second
  argument — and 티어즈오브메탈 reading into a pointer it had just loaded from
  its packaged `P/res/save.sav`: that file is the archived handset's memory
  structure with the handset's heap address inside, so it cannot be read on
  any other device (without the two `.sav` files the title reaches its mode
  selection). Both are written up in NEXT_SESSION.md.
- **LGT `MC_fsList` (0x19a), partially** (2026-10-15): `MC_fsList(dir, buffer,
  size, access_level)` lists a directory's children as NUL-terminated names
  ended by an empty one, 0 on success, M_E_SHORTBUF when they do not fit
  (wfeature's reading of its one caller). 뮤직팩토리 lists its folder of song
  folders at start and stopped at "Unknown LGT WIPIC SVC id 410". The store
  cannot be walked here yet, so the listing is empty: what a title wrote is
  not listed back (open; a repository listing is the missing piece).
- **`org.kwis.msf.io.Message` and `wec.SYSTheme`, `wec.DMInfo`** (2026-10-15):
  LGT links every class a module imports at load, so a missing one is a
  NoClassDefFoundError before the first frame. 간호사타이쿤2 imports
  `Message.<init>(String, byte[])` and `getData()`, the message framework's
  datagram, now a holder of the two. 월드장기체스 imports `wec/SYSTheme`
  (`FORMAT_SOUND_MA3`, `ITEM_GROUP_SOUND_DEFAULT`, `saveItem(IILString;[BI)I`),
  LG's theme store where a title offers a sound as a ringtone: the class
  exists, `OEMDevice.getSYSTheme()` answers an instance instead of null, and
  `saveItem` refuses (-1). 해적왕2007 (KTF) asks `wec/DMInfo.getDMInfo()` and
  then `gethandsetMIN()`, which answers what `HandsetProperty` answers for
  `MIN` (empty: a subscriber number is the user's decision, see 당신은골프왕);
  the title reported "플랫폼 예외 … Error" on the missing class, and now
  registers its consent over a connection that fails four times, then plays
  its intro (39 frames at 40 s). Result: LGT launched twice 68 to 70 of 79
  (간호사타이쿤2 to its town map, 뮤직팩토리 to its character; 월드장기체스 from
  FAIL to a white screen it repaints without drawing — an online game whose
  native module ends right after linking, open), none worse; KTF 273 to 274 of
  321 at 16 s (해적왕2007 from SHALLOW to OK), none worse.
- **`MC_grpRepaint` presents the screen framebuffer** (2026-10-15). The Clet
  runtimes (KTF and LGT) disable the MIDP display's own flush
  (`Display.disablePaint`), so the only way a frame reaches the screen is a
  flush from the C side; `MC_grpRepaint` only requested a Java redraw. A title
  that draws with `MC_grp*` into the screen framebuffer and relies on the
  repaint to show it was never shown: sega미니게임6 drew a thousand strings a
  second onto a screen that stayed white. `FrameBuffer::write` now notes a
  write into the screen framebuffer (a word in the core's global data page,
  beside the LGT runtime's own), and `MC_grpRepaint` presents the framebuffer
  when that note is set, then requests the redraw as before, so a title whose
  paint draws and flushes on its own (데몬헌터, 바이오크로니클, which a repaint
  change broke once before) is not shown a stale frame. Result: KTF 274 to 276
  of 321 (sega미니게임6 plays its intro story; 게임팩25 from FAIL to its title,
  loading and story), none worse; LGT launched twice 70 of 79, identical.
- **A KTF Java jump answers with both words** (2026-10-15). A jump
  (`JavaJump1/2/3`) runs its callee on a context of its own and carried only
  r0 back to the caller, so a `long` from a jumped method arrived as its low
  word; the native-call container (`CallNative`) likewise had its second word
  written as 0. Both now carry r1 as well (`RunFunctionResult<u64>` reads
  r0 and r1, what a `bl` would have left) — wfeature found the same with a
  title that took a digit out of `System.currentTimeMillis` by index. Result:
  KTF 276 to 277 of 321 (귀신사냥2007 from FAIL to its title and story), none
  worse; seven titles keep their status with a frame or two more or less,
  which a time value that now has its high word does (2006독일축구,
  메이플스토리 법사편 ×2, 무한의통통, 생과일타이쿤파이널, 일지매 영웅전기 ×2, all
  checked on contact sheets).
- **LGT titles ask for a restart on their first launch** (2026-10-15): 10 of the
  11 LGT WIPI titles a 40 s sweep classed STUCK or SHALLOW sit on the same
  screen — "게임이 정상적으로 다운로드 되었습니다. 안정적인 메모리 확보를 위해
  재부팅/재시작해 주세요" — and exit on a key. At start they `MC_dbExistsDataBase`
  a marker database, create it (open mode 4) when it is missing and show the
  message: the handset's first launch after a download. Every launch in a fresh
  directory is that first launch. Launched a second time in the same directory
  (`tools/sweep/smoke.sh` with `RUNS=2`), 9 of the 11 play: 라그나로크 바이올렛
  (story, then the village), 레이카르나, 붉은보석, 얍 (character creation),
  에바스토, 이터널사가3, 이터니티, 2008베이징올림픽 (options), 2010밴쿠버올림픽
  (in-game) — 58 + 9 = 67 of 79 on a second launch. The app keeps saves, so a
  user sees the message once. Still stuck after the second launch:
  블레이드마스터3 ("메모리 부족 … 단말기를 리셋해 주시기 바랍니다") and 학교가는길
  (black; the slot-12 call on an array element noted above).

Not API-crate surface, but blockers found while running real games:

- **LGT stdlib imports** — the C library import table is partially identified.
  Known: sprintf (0x3f7, identified via argument probing), strcpy/strcat/…,
  memcpy/memset, time/localtime. Unknown: 0x415 (two nearby pointer args,
  called ~70x at startup; wrong semantics eventually corrupt the app heap —
  blocks 데몬헌터) and 0x404 (single seed-like call, srand-shaped; stubbed).
- **MC_grpDrawString y origin differs per carrier** (2026-09-28): KTF platforms
  treat `y` as the text baseline (메이플스토리 도적편 KTF dialogue box evidence,
  2026-09), LGT platforms as the cell top. Verified by rendering all 72 LGT titles
  both ways: with the baseline shift 테일즈위버 이스핀편 draws "OK" above its button,
  바이오크로니클 puts dialog titles on the header border, 무한신맞고2009 overlaps
  story text with the picture, and the LGT build of 메이플스토리 도적편 hides its
  bottom caption behind an icon — all fit with `y` = top. The conversion now lives
  in the KTF `draw_string`; wie-lgt passes `y` through. (Matches wfeature's
  independent finding; ARAM uses top for both.)
- **LGT stdlib 0x408 = strncat** (2026-09-27, user report: 테일즈위버 막시민편
  quits the moment the ITEM tab opens). The item list formats prices with
  thousands separators via `strncat(dst, src, n)` (observed calls: n=1 of
  "1000", then "," then n=3 of "000"); the slot sits between strcat (0x407)
  and strcmp (0x409). Implemented; ITEM/SKILL/COMBO/HOTKEY/QUEST/SYSTEM tabs
  all open afterwards.
- **LGT WIPI-C SVC ids** — mostly mapped now. id 0xcf (graphics block) =
  MC_grpGetContext (implemented); KTF media slot 15 = MC_mdaSetVolume.
  **0x384..0x389 is the MC_util block in specification order** (Htonl, Htons,
  Ntohl, Ntohs, InetAddrInt, InetAddrStr — the same order as the KTF util
  table): 슈퍼액션히어로3 passes 0x385 the port 2508 and 블레이드마스터4 passes
  0x388 a pointer to a dotted-quad string right before its socket connect
  (2026-09-28). The earlier "0x384 polled every 64ms with 0xffff" stub
  (2008베이징올림픽) was therefore htonl(0xffff); it now returns the swapped
  value. 0x389 (InetAddrStr) stays unmapped until a caller shows its shape.
  id 0x19c is MC_dbListDatabases (upstream, 2026-09 sync; formerly our
  return-0 stub) — 슈퍼액션히어로3 boots past it either way.
- **MC_im block** (2026-09-28): LGT WIPI-C 300..304 is the input-method group in
  specification order — GetSupportedModeCount, GetSupportedModes, SetCurrentMode,
  GetCurrentMode, HandleInput — and the KTF graphics table carries the same five
  at 37..41. 제노니아1 (and 12 other LGT titles in the same cluster) calls
  count → modes at start-up, reads the first mode code through the returned
  `M_Char **`, tests it for "/L" or "/S" and then SetCurrentMode(2); with the
  old return-0 stubs it dereferenced NULL. The shared implementation answers
  the specification's vocabulary ("EN/L", "EN/S", "KO", "N123"); input is still
  not composed (HandleInput stays a stub).
- **LGT WIPI-C 1100 = MC_dbListDataBases(buf, len)** (2026-09-28): 뮤직팩토리 asks
  for the database name list at start-up. The repository cannot enumerate names
  yet, so the answer is the empty list (two NULs, count 0) — OpenDatabase still
  finds existing databases by name. (412 stays upstream's available-storage
  answer; the two ids are different calls.) 뮤직팩토리 then stops at unmapped
  db id 410.
- **LGT Java (Jlet) titles that fault inside their own code** (2026-09-28, with
  method-named WieErrors): 체스마스터, 레전드오브마스터, 학교가는길 read address 0
  inside the app's `startApp(String[])`, 배틀몬스터 inside a class `<init>()`.
  These are AOT-compiled Java methods invoked by wie, so something wie is
  expected to prepare (a static, a class object, a linked field) is still null —
  a disassembly task, not a missing API.
- **LGT stdlib 0x3f9 = vsprintf, 0x426 = malloc, 0x428 = free** (2026-09-28):
  당구마스터2010 calls 0x3f9 with (buffer, "han2bit.Dat", va_list) before
  loading that resource; 리얼사커매니저2009 calls 0x426 with 140/68/17 and
  keeps the pointer. malloc/free share MC_knlAlloc's heap and size header so
  blocks can cross between them. **0x415 = memmove, 0x40a = strncmp** (were
  return-0 stubs): 당구마스터2010 calls 0x415 with (dst, src, 0x17) between
  its memcpy and memset slots, matching string.h declaration order. (Slot ids
  cross-checked against wfeature's MIT table; behaviour implemented from our
  own traces.)
- **LWC members LGT titles resolve by name** (2026-09-28): `Component.hasFocus`
  (월드장기체스), `ShellComponent.serviceRepaints` (학교가는길),
  `TextBoxComponent.<init>(String,int,int)` (붕어빵타이쿤3),
  `TextComponent.iMode` field (레전드오브마스터),
  `InputMethodHandler.getCurrentMode`/`hideSymbolCard` (서든어택포켓,
  훼밀리마트타이쿤), plus `TextComponent.maxLength`/`m_td` (the text as a
  char[] — setString/getString now store and read it). Focus and input mode
  are tracked in fields; the rest are no-op stubs. Still open:
  `java/lang/Thread` vtable index 13 (메이플스토리2007 — the LGT ABI table only
  pins start=10 and setPriority=14), `org/kwis/msp/lwc/DialogComponent`
  (붕어빵타이쿤3), `wec/SYSTheme` (월드장기체스).
- **LGT Java vtable tables: Runtime/DataInputStream/Object/String** (2026-09-29):
  Java-linked LGT titles (`.raptor` lists `cldc wipijava …`) dispatch library
  methods through compiler-fixed vtable slots (`ldr r3,[obj]; ldr r12,[r3,#4*(i+1)]`),
  so a class missing from `data/lgt_java_abi.toml` gets only its parent's
  entries and slots past the end read 0 → `jump to unmapped pc 0x0`. 체스마스터,
  배틀몬스터, 학교가는길, 당신은골프왕(39 sites), 놈3, 일지매영웅전기 all call
  `Runtime.getRuntime()` then slot 13, i.e. `gc()`; 배틀몬스터 stores slot-25 of a
  `DataInputStream` into a `short[]` (`readShort`); 배틀몬스터 `Game.startApp`
  dispatches Object slot 5 (`notify`); 일지매 hits `String` slot 21 (`indexOf(I)`).
  The CLDC 1.1 declaration order — with Object overrides folded into their Object
  slots and word 0 being the compiler's instance-initializer callback — reproduces
  every previously confirmed index (Object 1/3/4, String 10/11/14/28/33/34,
  DataInputStream 23, InputStream 10-12/14/15), so the tables now carry the
  full CLDC order for Object, String, Runtime (11-13; exit=10 left unmapped on
  purpose) and DataInputStream (23-29). Thread follows it too once CLDC 1.1's
  `interrupt()` is counted (start 10, run 11, interrupt 12, isAlive 13,
  setPriority 14, getPriority 15, join 16, getName 17 — both confirmed indices
  land), which names 메이플스토리2007's slot-13 call as `isAlive()`. Result:
  체스마스터, 배틀몬스터, 일지매영웅전기 boot to their notice screens.
- **`org.kwis.msp.lwc.DialogComponent`** (2026-09-29): defined per the 1.1.1
  field list (extends ShellComponent; TYPE_NONE/OK/OK_CANCEL = 0/1/2,
  DLG_TIMEOUT/OK/CANCEL = 10/11/12, OK_BUTTON/CANCEL_BUTTON = 20/21,
  TIMEOUT_INFINITE = -1; a button-less dialog's documented display time is 3 s).
  당신은골프왕, 붕어빵타이쿤3 and 슈퍼액션히어로 all failed to link on the missing
  class; each imports only the 3-argument constructor, `doModal` and (two of them)
  `setButtonString`, and none reaches `doModal` in a 40-second boot. LWC does not
  paint, so `doModal` cannot show the dialog: it answers DLG_TIMEOUT for
  TYPE_NONE and DLG_OK otherwise, logging the title as a stub.
- **LGT Java import 0x64/0xfd = long-array store** (2026-09-29): `(long[] a, int
  i, int hi, int lo)`; 슈퍼액션히어로 widens an int with `asrs r5, r4, #31` and
  passes `r5` in r2, and stores `System.currentTimeMillis()`'s r0/r1 as r3/r2.
  Other unmapped entries of the same table seen in LGT binaries (not yet
  reached at runtime): 0x26 (7 titles), 0x38 (7), 0x40 (16), 0x5b (4 — the same
  four as 0xfd; returns a 64-bit value from `(r0, r1 & 0xff)`), 0x64 (16).
- **`java.util.Calendar.get(int)` = slot 19** (2026-09-29): 붕어빵타이쿤3 fills an
  `int[4]` from slot 19 with 1, 2, 5, 11 (YEAR, MONTH, DATE, HOUR_OF_DAY); the
  missing slot read the next heap word (string bytes "dgor") as a target. Only
  this slot is pinned. The title now runs past its notice to the Com2uS logo and
  its "속도 체크 중" screen.
- **Native-class instance fields live in an extension block** (2026-10-01): titles
  subclass wie's classes with layouts fixed by the LGT compiler against the
  handset's runtime — a Thread subclass puts its first field at word 2, Card
  subclasses at word 8, 12 or 13, Jlet at 5 or 6 (measured from field metadata
  across the library), while wie's Thread used words 0-8 and Card 0-16, so the
  two sides overwrote each other (스파이더맨3's `c extends Thread` read 1 =
  wie's `started` flag where it expected a reference). wie-defined instance
  fields now live in a per-instance extension block hung off the instance
  header's spare word (`unk1`, zero in the ABI), indexed per native class chain
  and recorded in descriptor `unk7`; only fields pinned in the ABI table stay in
  the app-visible storage, because compiled code reads those at a fixed word
  (java/lang/Class) or titles import them through the link tables (Font.face/
  style/size, Card.x/y/w/h, TextComponent.*). An imported instance field that
  is not pinned now fails the link with a message naming it.
- **GC roots from the guest** (2026-10-01): RustJava gained
  `Jvm::set_extra_roots`; the LGT runtime reports every register of every ARM
  thread context, of every guest caller suspended inside a nested
  `run_function` (their registers only exist in a Rust local while the callee
  runs — this was the reference that kept dying), and every word of every
  thread stack (whole stacks: a task suspended inside guest code keeps frames
  the live stack pointer does not cover). Words that pass the live-object
  header check become roots. 일지매영웅전기 went from 968 "not a live object"
  reports per run to 0 and 스파이더맨3/놈3 stopped panicking; 메이플스토리2007
  still reports a few dozen, so a root category is still missing there.
- **Resource streams are DataInputStreams on LGT** (2026-10-01): 슈퍼액션히어로
  dispatches slot 32 on the stream `Class.getResourceAsStream` returns and
  hands the result to `String.getBytes` — `DataInputStream.readUTF()` under
  the CLDC 1.1 order (readFloat 30, readDouble 31, readUTF 32). RustJava's class
  loader now wraps resource streams in the class named by the
  `rustjava.resource_stream_wrapper` property, which the LGT runtime sets to
  `java/io/DataInputStream`. `java/io/OutputStream` got its CLDC table too
  (close=14 from 메이플스토리2007's record writer).
- **Thread table corrected** (2026-10-01): the slot-32 call 슈퍼액션히어로 makes is
  on that resource stream, not on a Thread, so the earlier CLDC-order Thread
  entries beyond the confirmed start=10/setPriority=14 were dropped; the table
  keeps isAlive=13 as a guess and vtable_size 18.
- **LGT vtables carry 64 slots and missing-slot stubs are shared** (2026-10-01):
  every vtable wie allocates now has room for `VTABLE_CAPACITY` (64) entries, the
  slack filled with missing-entry stubs, and `set_vtable_entries` grows in place
  while the new table fits — instances created before linking appended an entry
  keep dispatching correctly, and a title that calls through a slot wie knows
  nothing about (학교가는길 lr 0x25c0, 훼밀리마트타이쿤 lr 0xc5544) fails with the
  class and slot number instead of `jump to unmapped pc 0x0`. The first cut
  made `make_svc_stub` once per slot per class, which exhausted the 4096-stub SVC
  region during `wie-lgt`'s own JVM test; the resulting fatal error was raised as
  a `net/wie/WieError` exception, defining *that* class failed the same way, and
  the retry recursed until the stack overflowed (macOS crash report:
  `define_class → JavaClassDefinition::new → Jvm::exception → new_class → … →
  define_class`). Three fixes: `ArmCore::shared_svc_stub` hands out one stub per
  `(category, id)` so all missing-slot stubs together cost at most 64; the stub
  region grew to 1 MB (65536 stubs — every Rust-implemented Java method the guest
  can call takes one, so the old 4096 cap was within reach of a large title);
  and `LgtJvmImplementation::define_error` aborts with both errors when a class
  definition fails while the error for an earlier failure is being raised,
  instead of recursing.
  The named stubs then exposed the next layers in one sweep: 학교가는길 called
  `java/util/Stack` slot 32, 훼밀리마트타이쿤 `java/lang/StringBuffer` slot 22, and
  서든어택포켓/턴 (both "no frame painted" before) `java/io/DataOutputStream`
  slot 19, then all three `java/io/ByteArrayOutputStream` slot 16. The CLDC 1.1
  declaration order reproduces every confirmed index in Vector (size 15,
  elementAt 23, removeElementAt 27, insertElementAt 28) and StringBuffer
  (append(Object) 17, append(String) 18, append(I) 23, delete 27), so those
  tables are now complete and Stack (push 32 …), DataOutputStream (writeBoolean 15
  … writeUTF 24) and ByteArrayOutputStream (reset 15, toByteArray 16, size 17)
  follow from them. 학교가는길 now runs its 40 s (one screen so far), the other
  three are next. Found on the way: `set_vtable_entries` must never grow a
  compiler-laid-out vtable in place — it has exactly `vtable_count` slots inside
  the module image — so in-place growth is limited to tables wie allocated on
  the heap.
- **놈3 is nondeterministic, not regressed** (2026-10-01): across identical
  `WIE_VCLOCK` runs it either passes the 이용안내 screen on the first key, sits
  there for 40 s with the paint loop running, or (base build, debug logging)
  stops calling wie altogether after 2 s with the title glyphs garbled. The same
  binary produces both outcomes, so the key-wait depends on something outside
  the virtual clock; finding the remaining source of nondeterminism is the
  prerequisite for debugging it (and the other flaky titles: 삼국지연의2,
  2006독일축구, 동전쌓기2006, 붕어빵타이쿤3's rare thread fault).
  Two sources found the same day, both hash-map iteration order (hashbrown's
  default hasher is seeded per process): `wie-backend`'s executor polled its
  tasks out of a `HashMap`, so which guest thread ran first in a step was a
  coin toss, and RustJava's `collect_garbage` destroyed the unreachable set in
  `HashSet` order, so the allocator's free list — and every later address —
  differed between runs. The executor now keeps tasks in a `BTreeMap` (spawn
  order) and the collector destroys garbage sorted by identity.
- **LGT Java import 0x64 = interface dispatch table** (2026-10-01): with
  ByteArrayOutputStream mapped, 턴's loader thread died with `Unknown lgt java
  import: 0x64`. The module's import thunks are 16-byte entries `{push {lr}; bl
  resolver; table; index}` whose resolver patches the entry into `ldr ip,[pc,#4];
  bx ip` after `get_import_function`, so a thunk address identifies its import.
  The five call sites of the (0x64, 100) thunk all read `[class+8]` (descriptor)
  then `[descriptor+8]` (name) of an interface class and call
  `import100(object, name)`, then index the result with a linked interface
  method index and call `[table + 4*index + 4]` — exactly what older titles do
  through 0x0a, which this compiler no longer emits. So 0x64 shares the
  GetInterfaceDispatchTable handler. (First guess "link class" was wrong: the
  per-class `fn_get_class` stubs call thunks 0x1403288/0x1403298 = (0x64, 11/12)
  = RegisterClass/ResolveClass, not 100.) `get_import_function` now logs the
  guest return address (`from 0x…`), and a missing vtable slot reports its
  caller and r1–r3.
  With 0x64 answered, 턴 called `[table + 4]` and hit `PlayGuide vtable index 0`:
  wie answered an interface dispatch request with the *interface's* vtable (fine
  for wie-defined interfaces, whose entries dispatch by name), but a generated
  class keeps a per-interface reference cell `{ptr_interface_class, target of
  method 0, target of method 1, …}` (PlayGuide: `0x1401334` → IEventHandler +
  five code pointers), and the title indexes that cell directly. The handler now
  walks the receiver's generated class chain for the cell whose class is the
  named interface and falls back to the interface vtable only for wie classes.
- **Collect on heap exhaustion; one guard for every raised wie error**
  (2026-10-01): with deterministic scheduling 붕어빵타이쿤3 aborted at 21 s with a
  host stack overflow. The crash report shows the loop: `Throwable.<init>` →
  `JavaLangString::from_rust_string` → instantiate → allocation fails →
  `jvm.exception(WieError)` → needs a `[C` → `instantiate_array` fails →
  `jvm.exception` → … The guest heap was simply full — the LGT runtime only
  collected inside two WIPI-C resource calls, so a Java title that never calls
  `System.gc()` runs until its 256 MB are gone. `instantiate`/`instantiate_array`
  now collect once on `AllocationFailure` and retry, raise
  `java/lang/OutOfMemoryError` if that still fails, and every site that turns a
  wie error into a Java exception goes through `jvm_support::error::raise`, which
  aborts with both messages when a failure happens while another one is being
  raised (the class-definition guard above is the same helper now).
- **InputStream / DataInputStream gaps** (2026-09-29): InputStream now carries
  the full CLDC order (skip(J)=13 backed by 배틀몬스터's loader thread; mark,
  reset, markSupported 16-18), and DataInputStream 19-22 (readFully x2,
  skipBytes, readBoolean — readFully([B)=19 by 스파이더맨3, readFully([BII)=20 by
  서든어택포켓). RustJava already implements all of them. 스파이더맨3 now plays
  through its title, difficulty select and first stage; 레전드오브마스터 and
  배틀몬스터 run the full 40 seconds.
- **`org.kwis.msp.media.Player.resume(Clip)`** looked up `start(Z)V` on the MIDP
  `Player` interface (which only has `start()V`) instead of `net/wie/SmafPlayer`,
  so 배틀몬스터 died on its first resumed clip.
- **LGT collector robustness + two root-set gaps** (2026-09-29): with keys
  delivered, 일지매영웅전기 and 스파이더맨3 panicked inside `collect_garbage` and
  놈3 did so in 2 of 3 runs (a preemption-timing shift from the changes above
  exposed it). A reference-typed instance word that does not point at a live
  object (header chain instance -> dispatch table -> class record whose vtable is
  that table) is now logged with its holder and read as null, and an object
  whose header no longer reads is leaked with an error instead of being sized
  and freed. That turns the panics into log lines (일지매 9 -> 28 frames) but the
  corruption behind them remains:
  1. **Thread subclass layout overlap.** LGT's `java/lang/Thread` has two
     instance words — 스파이더맨3's `c extends Thread` puts its first own
     reference at word 2 (bitmap `0x3f 0xc0`, MSB-first: words 2-9). wie's
     RustJava Thread occupies words 0-8 (id J, target, name, priority,
     interrupted, started, alive, daemon), so the app's fields and wie's thread
     state overwrite each other (words 6/7 read 1 = started/alive). Any app class
     extending Thread is affected; the fix is to keep wie's Thread state outside
     the two ABI words.
  2. **Guest stack is not a root.** AOT code keeps locals in ARM registers and
     stack; `System.gc()` (일지매 calls it 165 times in 40 s) can free an object
     that is only held there, and the pointer later stored into a field dangles
     (일지매 `atdata/ITEM_PREFIX` word 0). Needs a conservative scan of guest
     stacks as extra roots (a RustJava hook).
  The bitmap bit order itself checks out: `ITEM_PREFIX` has five instance words
  and bitmap `0xf8` — exactly words 0-4 MSB-first, while LSB-first would mark
  words that do not exist.
- **Next layers found while doing the above** (2026-09-29): 당신은골프왕 divides
  by `getSystemProperty("PHONENUMBER").length()`; wie returned "" then, so it
  raised `/ by zero` at lr 0x576f (fixed 2026-10-29, see Phone-number DRM).
  슈퍼액션히어로's thread calls slot 32 on an object that is a plain
  `java/lang/Thread` in wie — no CLDC Thread has that slot, so the object in that
  static differs from the handset's; not traced yet.
- **LGT field-import placeholder for wide fields** (2026-09-29): the per-class
  field import tables carry one entry per 32-bit word, so the high word of a
  `long`/`double` field is an entry whose name and descriptor pointers are both
  0 (학교가는길 `an.cB J`). wie read it as a string → `Invalid memory access;
  address: 0` while linking. `link_field_imports` now gives that entry the low
  word's index + 1.
- **Diagnostics** (2026-09-29): the ARM engine logs `jump to unmapped pc … (lr …)`
  and `memory fault accessing … at pc …`; `JavaMethod::run` refuses target 0
  with the method name; missing-vtable stubs already named the class/index;
  `RUST_LOG=wie_lgt=debug` now prints `Registering/Preparing LGT Java class`,
  `Linking public class … @tables`, and preparation errors carry the class name.
  Later the same day: every imported field/virtual/interface member is logged
  (`Imported virtual method …`), a faulting guest call logs the receiver still in
  r0 (`r0 at fault: … (class, N vtable slots)`), and guest-raised divide-by-zero
  logs its call site.
- **Hidden fields were one field** (2026-10-07, RustJava): a class may declare a
  field with the name and type of a field of its superclass, and obfuscators give
  private fields the same short names up and down a hierarchy (6 of the 105
  ez-java and 6 of the 90 SK-VM titles have such pairs). `getfield` / `putfield`
  looked the name up from the object's class instead of the class the reference
  names, and an instance kept its values by name, descriptor and flags, so the
  two were one field twice over. 샤먼슬레이어's game canvas (`h.R` and `g.R`, two
  private Images) cleared its superclass's back buffer every frame and threw
  NullPointerException from `paint` 300 times in 12 s behind a black screen.
  Bytecode now resolves a field from the referenced class
  (`Jvm::get_class_field` / `put_class_field`) and a field's identity includes
  its declaring class. Native code still finds fields by name from the object's
  class: where a title's field can hide the library's, name the class. 23 ez-java
  MIDlets declare their own `display`, which made `Display.getDisplay` hand out
  their null; `MIDlet` reads its own through `get_class_field`. So does WIPI's
  `Card` for `x`/`y`/`w`/`h`/`canvas`/`display`: 북천항해기2 (KTF) has fields of
  those names in its Card subclass, `Card.repaint` saw a card of no size and asked
  for nothing, and the title showed a collapsed menu behind an exception per
  frame. It plays now. Other classes titles subclass keep the hazard (`Thread`'s
  `name`/`priority`/`alive`/`started`, `TimerTask.state`, `Displayable.title`,
  lwc `Component.focused`); no title of the scanned libraries collides there.
- **Java threads are time sliced** (2026-10-07, RustJava): threads are cooperative
  tasks, and a loop that never blocks — `repaint()` then spin until `paint` has
  run, or poll `currentTimeMillis()` — kept the event thread from ever running
  (길거리축구, 바람의나라, 영웅서기-이안편, 지혜의 검, 프란체스카맞고 hung). The
  interpreter now yields every 2000 bytecodes, in the range of KVM's own slice;
  under the virtual clock this stays deterministic.
- **`invokespecial` resolves through the superclasses** (2026-10-07, RustJava):
  `super.getWidth()` in a MIDP 1.0 Canvas subclass names `Canvas`, where the
  method is `Displayable`'s — NoSuchMethodError in 나이트세이버, 무한의룩,
  에인션트 엠파이어2, 엑스피드스노보드2006, 햄버거타이쿤.
- **`showNotify` / `hideNotify`** (2026-10-07): were neither declared nor called,
  and 96 of the 105 ez-java titles override `showNotify`. 샤먼슬레이어 starts its
  loop paused and waited for the call forever. They are told with the first paint
  after the displayable changed and not from within `setCurrent`: 미니고치's
  `startApp` goes on setting up what its `showNotify` draws with after it has
  called `setCurrent`.
- **One `paint` for one repaint request** (2026-10-07): `Canvas.serviceRepaints`
  painted whether or not a repaint was pending, and `repaint` asked the host for
  a redraw whose event painted once more after `serviceRepaints` had already
  done it. Titles advance their state in `paint`: 림오브팬텀 draws its dialogue on
  the first paint of a state and clears the text, and the second paint drew the
  empty box over it. `serviceRepaints` now does nothing without a pending
  repaint, and `repaint` only marks the request, which the event thread services
  when its queue is empty (after input, before `callSerially` callbacks). A host
  redraw still always paints: that is how WIPI-C's MC_grpRepaint reaches a clet
  (바이오크로니클 and 데몬헌터 stayed black in an attempt that made host redraws
  conditional), and what a window being exposed needs.
- **Exceptions from `paint` and key handlers are swallowed**, as on a handset, and
  logged at `warn`. A sweep at the default log level sees nothing of them — the
  title keeps running, on a stale frame. `tools/sweep` logs at warn and counts
  them (`EXC xN`); a few per title at screen changes are the title's own
  (a paint that finds its next screen not loaded yet).
- **`DataInputStream` around null** (2026-10-07, RustJava): reading from one
  panicked the host; it is the NullPointerException titles catch around a
  missing resource (first frame of several ez-java titles).
- **KTF database slot 4 is a seek, slot 6 by name deletes** (2026-10-08, user
  report on 이노티아 연대기 (KTF, 루오네의 방랑자): plays, but after saving and
  restarting "저장 공간이 부족합니다" every time). Disassembly of the title's
  data check (`0x10bc00`, found through the caller address the WIPI-C
  dispatcher now logs at trace level): it measures a database as
  `slot4(h, 0, 2) - slot4(h, 0, 0)`, so slot 4 is `seek(handle, offset,
  whence)` returning the new position, with the C `SEEK_SET/CUR/END` values.
  The earlier reading (`(h, 0, 2)` as a rewind returning 0) made every size 0:
  the title took its 600 KB of map/monster/tile data for missing, asked to
  download it, and could not get past the title screen without a server.
  `select_record_ktf` now is `seek_record_single`. Its save path deletes the
  slot by name through slot 6 `(name, 1)`, checks it is gone and writes anew;
  the name-keyed form was a no-op, so every save after the first reported
  "에러 발생". It now deletes the database. Storage: the title demands 10 KB
  free (`0x11fa6c`) to continue or start, and the data size to download; with
  the 1 MB limit and 623 KB of data it has 425 KB. Verified: data present →
  menu → new game → village → save → save again → restart → 이어하기 loads the
  slot (the message in the report was not reproduced with the library's
  archive, where the released build never gets past the download prompt).
  With sizes no longer 0, 영웅서기3 went on to slot 15 on an opened save after
  seeking to its end and before seeking back: `tell(handle)`, now implemented
  as the stream position.
- **`ClassLoader.loadClass` is synchronized** (2026-10-07, RustJava): our loader
  of native classes takes a class's prototype out of its table when it defines
  the class, and registering the class yields. A second thread needing the same
  class for the first time meanwhile found it neither loaded nor in the table:
  NoClassDefFoundError for `org.kwis.msp.lcdui.Graphics` in 한게임신맞고1 (KTF),
  whose timer thread and the event thread now both paint early. Java declares
  the method synchronized; with that the second thread waits.
- ~~**WIPI `DataBase.openDataBase(…, create=false)` still creates** (2026-10-07)~~
  — fixed 2026-10-15: a missing database is a DataBaseException without
  `create`, and `deleteDataBase` of a missing one throws too, as the
  specification says (모바일크래프트2 and 전국호텔왕plus catch it to tell a first
  start from a saved game). What stopped this before was not `toString` but
  **the KTF catch block never getting the object**: a KTF method's prologue
  registers an exception-handler record on its stack and saves its registers
  with a setjmp (`stm r0!, {r4-r11, ip, sp, lr}`); on a throw, `handle_exception`
  longjmps through the record's restore function with the matching table
  entry's `target` in r0, the method compares r0 against its handler ids, and
  the catch block loads the thrown object **from the record's word at +16**
  (`JavaExceptionHandler.unk3`) before using it — 미니게임파티's `… + e` read a
  stale word there, passed it to `StringBuffer.append(Object)` and got the
  AbstractMethodError for `Object.toString` on a non-object. The word is now
  written before the unwind. Read from the title's code: method `o.*()V`,
  handler at fn_body+0x104, `ldr r3, [sp, #0x18]` right after `cmp r0, #0x104`.
  Sweeps against the previous build: KTF 321 titles at 16 s: 241 to 244 progress, none worse — 루빅스큐브, 물가에돌튕기기2 and 시네마타이쿤 (the "Invalid memory access / NullPointerException in startApp" cases above, which were catch blocks working on a stale word) now start, 해적왕2007 gets to its next layer (`wec/DMInfo`); LGT WIPI 79 at 40 s and SK-VM 90 at 40 s identical.
- **What the ez-java work did to the other platforms** (2026-10-07, sweeps
  against the build before it; 40 s, KTF 16 s): none of the above is ez-java
  specific. SK-VM: 70 of 90 titles progress, 58 before, none worse — (SKT)
  삼국지연의, (SKT)매직히어로 슐, 닥터k (both), 메르헨전기, 미니게임츄리닝 and
  엑스피드스노보드 no longer fail at start; Chaos블레이드, [SKVM]얼라이브,
  댄스배틀오디션, 에이지오브엠파이어2 and 파파라치타이쿤 get past a screen they sat
  on. KTF: 240 of 321, 236 before — 북천항해기2 (Card fields), 동전쌓기에볼루션,
  미니게임의달인, (KTF)아포칼립스; 테트리스2006 shows the same static screen one
  sample earlier and counts as one frame less. LGT: 57 of 79, 붕어빵타이쿤3 no
  longer runs out of heap after 21 s (three minutes checked). Which change does
  that was not isolated; sharing the default Font alone is not it.
- **SK-VM API the titles reference and nothing defines** (2026-10-07, static scan
  of the 90 titles with `tools/scan`): classes `com.xce.lcdui.TextComponentHandler`
  (15 titles), `com.xce.net.Socket` (7), `javax.microedition.lcdui.TextField` (7),
  `com.xce.jam.XBrowser` (6), `com.xce.lcdui.XEventHandler` (3),
  `com.xce.io.ByteToCharConverter` (2), `com.sun.midp.lcdui.InputMethodHandler`
  (1); methods `Image.<init>()` (6: titles subclass Image, and 디지몬 RPG II,
  포켓올림픽, 바운티블루스, 어스토니시아ep2 and ep3 fail on it at start),
  `Displayable.repaintIM` (4), `Graphics.getPixel16` / `setPixel16`
  / `dumpRGB565` / `getImage` / `getRedComponent` (and green, blue, gray) /
  `getStrokeStyle` / `setStrokeStyle` (2, 어스토니시아ep3 twice),
  `XDisplay.clear`, `Toolkit.*Img` (매지컬프린세스), `PrintStream.println([B)`,
  `System.exec`. Reaching one is a NoSuchMethodError or NoClassDefFoundError.
- **Phone-number DRM** — titles read `PHONENUMBER` (C `MC_knlGetSystemProperty`
  and Java `HandsetProperty.getSystemProperty`), and what they want from it
  is a length, not a value. Measured on 2026-10-29 over the 125 KTF and LGT
  titles that name the property, with an empty number, eleven digits and four:
  - LGT 당신은골프왕 divides by the number's length (empty: `/ by zero`).
  - LGT 크로이센 copies all but the number's last four digits to compare a
    prefix with its test handsets; an empty number made that copy 4 GB long,
    the read ran off `.bss` and the host overflowed its stack turning the
    fault into a Java exception.
  - KTF 이노티아연대기1 treats four digits or fewer as a handset with no line
    and plays the data it ships; five or more is a subscriber it can bill, and
    it asks to download that data again and loops on the connection failure.
  - LGT 슈퍼액션히어로3 substitutes its own built-in number when it is given
    four digits or fewer (this is why an empty number "passed" it).
  - KTF 이노티아연대기2 runs its offline certificate flow the same with all three.
  - With any number, several Gamevil titles (놈ZERO, 뮤직팩토리, 하이브리드2)
    offer the network authentication they skipped with none, fail it and go on;
    붕어빵타이쿤3 and 게임빌2010슈퍼사커 get further.
  Four digits (`0100`) is the one length all of these accept, so both sides
  answer it. `MIN` is unchanged (C: eleven digits, Java: empty). If a title
  turns up that needs a full-length number, the answer becomes a host setting
  rather than a constant (wfeature reached the same conclusion). Result: KTF
  16 s launched twice 282 of 321 identical; LGT launched twice 70 to 72 of 79
  (당신은골프왕, 크로이센), none worse.
- ~~**WIPI-C text rendering (tofu)**~~ — fixed: MC_grpDrawString decoded
  strings as UTF-8, turning EUC-KR Korean into replacement glyphs. Now
  decoded as EUC-KR like the other WIPI-C string APIs. Affects every game
  that draws Korean through the native path (2008베이징올림픽 now renders
  Korean correctly).
- **KTF loader** — "wipi init failed 0xffffffff" during init is often a
  missing class the loader tries to resolve (e.g. 멋지다김밥군 needed
  org.kwis.msp.lwc.GrabKeyListener, now added). Other apps crash in
  startApp itself (루빅스큐브: Invalid memory access; 시네마타이쿤:
  NullPointerException) — both were catch blocks reading the thrown object
  from a word the runtime never wrote (see the KTF catch-record note of
  2026-10-15 above); they start now.
- **KTF bytecode-only apps** — some KTF jars ship a Java-bytecode main
  class instead of ARM AOT code (셔터-영혼의울림, 헬싱). KTF classes live as
  ARM structures and interpreter instances cannot cross the value boundary
  (wie_ktf value.rs as_raw needs an ARM pointer), so these apps cannot run
  yet; define_class_java and the boot path now report a clean error instead
  of panicking. Full support needs interpreter/ARM instance interop.
- **DRM-encrypted dumps** — some dumps contain an OMA DRM DCF container
  instead of a real jar (inner file starts with `odcf`; 정통맞고2007).
  These cannot run without the decryption key, on any emulator. The jar
  open failure is now reported as a clean ZipException instead of a panic.
- **KTF instanceof (java_check_type)** — keep the permissive
  `unk != 0 => Ok(1)` fallback despite its "is it correct?" TODO. KTF uses
  a vtable-based custom class hierarchy that jvm.is_instance cannot resolve,
  so replacing the fallback with a "correct" instanceof regressed most KTF
  games (28->16 in the sample) — verified and reverted. (루빅스큐브's
  Invalid memory access in startApp was the catch-record word, not this
  check; fixed 2026-10-15.)
- **Thread context class loading** — Class.forName from app threads can fail
  to see app classes ("No such class: i"); blocks some SKT games after boot.
- **Guest heap pressure** — one LGT app exhausts the guest heap after long
  runs ("Allocation failure"); leak vs. heap size not yet determined.

- **KTF boot failures by signature** (2026-10-15, after the catch-record fix, 52
  of 321 titles failed in a 16 s run; grouped by their first error):
  - 10 × "Unknown archive format": the files sit under one directory
    (`W/apps/<id>/…` handset dumps, `이노티아연대기1-wipi1.2/`, `fifa07/`, EUC-KR
    folder names) and the loaders look for `__adf__` at the root. The app
    (`wipi_core::normalize_archive`) now strips the directory that holds the
    platform marker (`__adf__`, `.msd`, `.jad`) when no platform recognises
    the archive as it is.
  - 5 × `NumberFormatException: For input string: ""` in startApp (요구르팅,
    2006월드올림픽, 드래곤나이트2, 메이플스토리 궁수편, 알바_전설_편의점2):
    `HandsetProperty.getSystemProperty("VOLUMELEVEL")` answered "" and the
    titles parse it (the number of volume steps, which they divide by). The
    property table now carries a handset's answers (wfeature's values:
    VOLUMELEVEL 5, VIBRATORLEVEL 0, RSSI/battery levels, TIMEZONE, ESN, the
    ANNUN_* flags); PHONENUMBER, MIN and PHONEMODEL stay empty on purpose.
  - 4 × `Unimplemented: 4: stub` (sega미니게임6, 마법상점타이쿤2 ×2, 컴투스포춘골프3D):
    WIPI-C table 5, which the method table only stubbed. It is the
    **record database** of the specification's `MC_db*` section in that
    section's order (0 open `(name, record_size, create)`, 1 close, 2 delete,
    3 insert, 4 select, 5 update, 6 delete-record or delete-by-name, 7 list,
    10 count, 11 record size, 12 the storage still available) — what table 7,
    wie's stream-style "database", is not: that one is the `MC_fs*` file API
    (open/read/write/close/seek, the attributes at 5, remove at 6, **`MC_fsMkDir`
    at 8** — previously the fatal "MC_dbSortRecords" stub 겟앰프드 and 티어즈오브메탈
    died on; a directory now costs nothing — list at 10, tell at 15, exists at
    16). Table 4 is the input-method block; entries 3 and 4 answer the mode
    count and the mode table the way LGT's block does. Both identifications
    are wfeature's, from call sites and the specification's section order.
  - 3 × a host panic in `Graphics.setFont` (서든어택 ×2, 절묘한타이밍): the titles
    pass a null font; it now selects the default font as MIDP does.
  - Left: 셔터/헬싱/코에이 삼국지 영걸전 (bytecode main class, structural),
    영웅전설3_하얀마녀 (an undefined ARM instruction while loading a class),
    3 × "Allocation failure" (붕어빵타이쿤3 KTF: guest heap), 3 × `memory fault`
    (테일즈판타지 …), MC_grpEncodeImage (마스터오브소드3 ×2), MC_knlReserved4
    (액션히어로3D), 강호동맞고2 (`com.ktf.kfc.GTextField`), two broken zips.
  - Result: KTF 321 at 16 s: 244 to 261 progress (52 to 31 failing), none worse. 요구르팅, 드래곤나이트2, 메이플스토리 궁수편, 알바_전설_편의점2 (the VOLUMELEVEL parse), 겟앰프드 (MkDir), 마법상점타이쿤2 ×2 (the record database), 서든어택 ×2, 치킨타이쿤 ×2 (the null font), 이노티아1 ×2, 피파7, 하베스트타이쿤 ×2, 헬로우닌자 (the wrapped archives) start and were looked at on contact sheets (in-game, menus, story). Moved to a next layer: 2006월드올림픽 and 티어즈오브메탈 fault after nine frames, sega미니게임6 faults at address 0 right after its first MC_dbInsertRecord, 컴투스포춘골프3D at address 4, 리얼싸커2009 ×2 show "Data 인스톨에 실패했습니다" (their packaged `P/` data is not found by the record database yet), 이노티아연대기2 ×2 "메모리에러".

## Carrier Extensions (not implemented)

KTF's carrier-specific Java namespaces are not implemented; platform crates
`wie_ktf` / `wie_lgt` contain only boot/ARM/JVM glue. LGT's `mmpp.*` is
`wie_mmpp`, see above.

- **KTF** — `com.ktf.kfc` (~32 GUI widgets). Started: GForm, GFormBase,
  GMenubarForm (constructor-only, ShellComponent-based — enough for
  미니게임패밀리 to boot to its game-select screen), GFormComponent (a form
  that records where each child is placed) and ChoiceText (strings and
  selection; drawn and stepped by the shell's card). Remaining: GButton,
  GList, GMenuBar, GTextField, GMsgBox, …, `wec` (~25 hardware: Camera, GPS, AddressBook, SubLCD,
  WakeupTimer, …), `com.ktf.ext.am`.
- **LGT** — remaining of `mmpp.*`: `mmpp.media.Beep`, `LED`,
  `mmpp.media.phrase` (ringtone), `com.velox.SISAniImage`.

## Priorities

Common gaps ranked by how many games they affect:

1. ~~**Fonts (MIDP)**~~ — done: `wie_midp` Font stores the point size and
   Graphics honors it. Remaining: `wie_wipi_c` `get_font*` metrics and
   face/style rendering.
2. ~~**Audio playback (SKVM)**~~ — done: `WieAudioClip` plays through the
   backend SMAF audio. Remaining: volume levels short of silence, mute and
   pause/resume across crates.
3. ~~**Display capability queries**~~ — done for the color/depth/repeat
   queries (report against the 16bpp color framebuffer). Note: only lightly
   exercised by the current 31-game sample (getBitsPerPixel by one game), so
   this was a correctness fix more than a game-unblocker. Device capability
   stubs remain.
4. **UI components** — LWC widgets, MIDP Command/Alert/Form, SKVM XTextField.
5. **Carrier extensions** — KTF `kfc`, LGT `mmpp.media`, SKT missing classes.
   Prioritize empirically (see below).

## Verifying Priorities Empirically

Static gaps are not the same as gaps that break real games. The `library/`
collection (KTF, LGT, SKT, APK) provides real apps. Running a sample from each
carrier and collecting `tracing::warn` output from STUB paths shows which
missing/stubbed APIs are actually called — fill those first rather than
implementing surface that no game exercises.

Latest full boot run (2026-07-28, 313 games, headless, virtual clock, 8s):
**226 run and paint (72%)** — up from 221 after this change set (놈3/
로스트아일랜드/서울타이쿤2/심시티/추억의달고나 boot deterministically now;
거상(벚꽃단의음모) newly boots; 만귀토벌전 regressed to a reported error
because the p/ fix lets it run further into a null access). Note the
virtual clock undercounts CPU-heavy games against a wall-clock cap: 귀혼무사편
and 어스토니시아 ep1-3 need a larger cap (or real-time mode) to finish
booting and are counted as booting above.

### Flakiness root cause (2026-07-28)

The run-to-run flips (exit 0 ↔ panic) were traced to the real-time clock:
`Executor::tick` budgets stepping by wall-clock (8ms) and sleep wakeups use
`Platform::now()`, so scheduling interleaves differently every run and
machine-load-dependent init races (paint before resources load, JVM entry
before thread registration, class reads during init) surface probabilistically.
Verified with a **virtual clock** (app-repo headless `WIE_VCLOCK=1`: `now()`
advances 1ms per call): previously-flaky 로스트아일랜드/서울타이쿤2/심시티/
추억의달고나 all became 10/10 clean with bit-identical frames. Reclassified
under the virtual clock:

- 놈3 — *deterministic* crash, not flaky. Root-caused (2026-07-28, this
  change set): ① its bundled save probe `/nom` failed because lowercase
  `p/` archive entries were not mounted (only `P/` was trimmed) — fixed, 19
  games bundle lowercase `p/` files; ② the game then calls a String
  constructor through an index-free ARM dispatch that lands on
  `<init>([CII)V` while clearly intending `<init>(Ljava/lang/String;)V`
  (arg0 is a String, the two ints are stale pointers). Passing a non-array
  where an array is declared is no longer wrapped as an array, so this now
  raises a catchable IllegalArgumentException instead of a Rust panic — the
  crash class is gone, but the game still parks on a black screen; the
  mis-dispatch itself is still open. Discovered along the way: the KTF
  method/field name struct's leading byte is not a constant 0 but the low
  byte of the Java string hash of `"descriptor+name"` (verified 17/17
  against real game lookups) — we now write it correctly.
- kbo프로야구/탁재훈신맞고/2010밴쿠버올림픽 — *deterministic* hangs
  (CPU-bound before the first paint), not timing races.
- 크로스워드 — still nondeterministic even under the virtual clock with a
  clean data dir (boot NPE ~50%); a second-order source remains (host hash-map
  iteration order is per-process seeded). Follow-up.

### Progression tiers (T2/T3 re-measurement, 2026-07-28)

All 221 boot-ok games, virtual clock, contact-sheet visual classification.
Initial pass used a 16s key scenario; non-T3 games were re-measured with a
30s scenario (OK×5 spread 4–16s, DOWN@19 OK@22 5@25) after discovering the
16s window undershoots slow boot sequences (carrier notices + logo chains) —
that alone reclassified 33 games upward. Final:

- **T3 (menu navigation or beyond): 159** — 34 visibly reach gameplay
  (updated after the p/-mount/name-tag/non-array change set: 거상, 로스트
  아일랜드, 서울타이쿤2, 심시티, 추억의달고나, 크로스워드 joined T3; 심시티/
  달고나/크로스워드 reach gameplay).
- **T2 (responds but stuck): 23** • **T0 (no input response): 26** •
  **blank screen: 18** • boot error: 1 (만귀토벌전)
- 크로스워드 still boots only ~50% of the time (host hash-order dependent,
  open) but plays the puzzle when it does.
- By carrier: KTF 128/158 T3, LGT 18/45, SKT 13/19.

Re-measured 2026-08-04 after the callSerially-delay and LWC/media-method
fixes (full boot batch + 30s re-scan of the non-T3 games, no demotions):

- **T3: 172 (+13)** • **T2: 24** • **T0: 17** • **blank: 13**. By carrier:
  KTF 137/164, LGT 22/45, SKT 13/19.
- Beyond the games fixed by name earlier this session, the re-scan caught
  side-effect unblocks (callSerially/LWC reached loops we hadn't retried):
  아르덴전기, 화장빨인생, 던파귀검사편, 리듬스타2, 메이플스토리_도적편,
  아니마 all T2 → T3.
- Boot count is ~flat: 뮤_흑기사편 newly boots; 슈렉3 now progresses to its
  logo (callSerially) then crashes on the `address 0` bucket instead of
  freezing; the CPU-heavy games (귀혼무사편, 어스토니시아 ep1-3) and 크로스워드
  are virtual-clock wall-cap / boot-flaky artifacts, not regressions.

Remaining non-T3 buckets (from the 30s sheets):

- **Gamevil "empty dialog" cluster** (제노니아1/2, 하이브리드2, 놈ZERO):
  native WIPI-C (Clet) games behind LGT's thin `CletWrapperCard` Java shim.
  Re-investigated 2026-07-29; earlier "proprietary SVC 2000 / network-gated"
  notes were both **wrong** and are retracted:
  - No unknown SVC in normal runs. The "SVC 2000" only appeared after an
    experiment that faked `MC_netConnect` success, sending the game down a
    path with an uninitialized socket handle; the garbage r12 (SVC id is read
    from IP) surfaced as a bogus number — an experiment artifact.
  - **Not network-gated.** With no injected input the game makes *zero* net
    calls; `MC_netConnect` only fires as a reaction to pressing OK on the
    dialog. So the resting state is reached without any networking.
  Actual observed state: resources load cleanly (fonts .ft2, particles .ptc,
  UI .mpl/.pzx — no NOENT), the main loop runs (setTimer ~470/run), and every
  frame the game redraws one dialog: a light-gray panel (`FillRect` 0xdefb),
  white/gray beveled border, an **empty** dark inner box (`FillRect` 0x3186,
  uniform — verified by inverting the fill: zero content pixels), and an
  **unlabeled** orange button (`FillRect` 0xf580 + bevel lines). Crucially
  there are **no glyph draws anywhere** — the game renders all chrome via
  DrawLine/FillRect but never emits the dialog's message text or button label.
  So the text content is simply absent from the game's own state, not lost in
  our text path. Dead ends ruled out (2026-08-01): the game probes for
  `com/MainUI.mpl`/`GameUI.mpl`/`Title.mpl` which the jar ships only as `.gui`
  (different magic — `.gui` `01..`, `.mpl` `30061a..`, `.pzx` `PZX`), gets
  NOENT, and continues fine — this is normal optional-resource probing, not
  the cause (a `.mpl`→`.gui` fallback served nothing and changed nothing). The
  dialog chrome is drawn procedurally, not from a UI template. Pinning why the
  game emits no glyphs needs ARM/bytecode stepping of its draw path — a large
  dedicated task; do not re-chase the missing-`.mpl` lead.
  - **[2026-08-11] CONFIRMED — the "no glyphs" symptom was the GetFramebufferBpp
    render-path bug (fixed below), NOT a missing text path.** The earlier
    conclusion ("the game emits no glyphs") was wrong: the glyphs *were* being
    drawn via the game's own custom 32-bit blit, which the draw-call
    instrumentation didn't count and which wrote garbage into our 16-bit
    framebuffer. With the bpp fix, **제노니아1, 놈ZERO, and 하이브리드2 all now
    render their full Korean text** (the "이용안내 … 아무키나 누르세요" standalone-game
    notice) instead of an empty/garbled dialog. So the whole cluster's rendering
    is resolved by one 6-line fix. The remaining blocker is a different one: these
    are network-featured games (ranking/mail/item-gift over `MC_netConnect`) but
    are **단독형 (standalone) — playable offline**; pressing a key past the notice
    reaches a real main menu (이어하기/새게임), and 새게임 → "해당 슬롯에 데이터가
    없습니다, 새로 시작하시겠습니까 [예/아니오]". Confirming 새 게임 then crashes in the
    save-data-init path: an accessor object's `this+0x8` field holds a wild pointer
    (`0xfffe0808`) — set at game pc `0x35fcc` from the return of game fn `0xa590`,
    which returns a stale/corrupt entry from a per-index accessor table
    (`this+0x10`, 8-byte stride) rather than a fresh alloc. Root cause not yet
    pinned (a level deeper than the bpp fix); this is the next lead for the cluster.
    Do NOT re-chase the missing-`.mpl`/no-glyphs leads.
- **테일즈위버 막시민편** (LGT Clet — investigated 2026-08-24): **plays fine, no
  emu bug.** Renders perfectly (intro notice, title "press any key", main menu, the
  바이오리듬 offline feature). The user's reported "408 오류" is the game's own
  **"서버 접속에 실패했습니다. 재접속 또는 문의처로 연락주세요"** dialog on "게임시작":
  our `MC_netConnect` returns `M_E_ERROR`, so the first connect attempt shows this
  dialog. **But it is NOT a hard block** — dismissing/retrying the connect a few
  times (netConnect fired ~3× in a headless run before it advanced) lets the game
  fall through to offline character creation: **스타일 선택 (물리복합형/베기형/마검사형)
  → in-game town map with NPCs → story cutscene (르베리에 dialog)**. Full offline
  gameplay works; only online extras (ranking/mail) need the dead server. (An
  earlier note here claiming "not fixable without a server" was wrong — corrected
  after the user pointed out that retrying works.) Faking a *success* callback is
  the wrong fix: it pushes the game into the socket protocol and dies with
  `Unknown LGT WIPIC SVC id 2000` (제노니아's uninitialized-socket artifact) — the
  M_E_ERROR + retry path is the one that actually reaches gameplay. Possible future
  UX polish: make the connect fail fast so fewer manual dialog dismissals are needed.
- **`MC_grpGetFrameBufferBpp` returning 0 for a stale handle** (fixed 2026-08-06,
  리듬페스티발): the API read the passed framebuffer handle and returned its `bpp`
  verbatim. Some Clets pass a stale argument register here (real handsets treat
  pixel depth as a fixed screen property independent of the argument), so the
  handle resolves to zeroes and the API returned 0. A game then compares the
  screen depth against 16, picks a **32-bit** render path, and blits 32-bit
  pixels into our 16-bit framebuffer — garbling every sprite/glyph *and*
  overflowing the draw buffer into the adjacent heap (this is the actual source
  of the `getNextEvent` "Allocation failure" for these games, upstream of the
  corruption-resilient heap walk that only contained it). Fix: fall back to the
  framebuffer depth (16) when the handle doesn't resolve to a real framebuffer.
  리듬페스티발 now renders text/sprites and its heap self-overflow disappears
  (header repairs drop from firing every frame to zero).
- **Integrity/re-download notices** (2008베이징올림픽, 레이카르나, …): the
  game itself decides it is corrupted and parks on a "download again" screen.
- **Network-consent popups** (리듬스타2, 이터널사가3, …): stuck on a
  connect-confirmation dialog the standard scenario cannot answer.
- **Key-ignoring notice screens** (에바스토 etc.): keys verified delivered to
  the clet (`CletWrapperCard.keyNotify`), game still waits on something else.

### callSerially(Runnable, delay) frozen-loop fix (2026-08-01)

Sweeping the T0 ("no input response") and BLACK buckets found a shared cause:
`org.kwis.msp.lcdui.Display.callSerially(Runnable, int)` was a no-op stub that
dropped the runnable. Several games bootstrap their entire game loop with a
single `callSerially(runnable, delay)` call, so dropping it froze them on the
first painted frame (looked like T0) or before first paint (BLACK). Fixed by
enqueuing the runnable on the event loop like the no-timeout overload (the
delay is ignored — we have no delayed scheduler here — which is fine for loops
that re-schedule each frame). All 6 games that hit the stub now advance:
광수의똥/데빌헌터/푸시푸시삼국지/피자타이쿤 reach full menu navigation (T3,
피자타이쿤 was BLACK), 리얼사커2007 reaches its title/loading, 슈렉3 gets to
its logo then hits a separate null-access. 31-game regression unchanged.

### Missing method fills (2026-08-01)

Aggregating "Method X not found" fatals across the boot batch showed each is
one game, but several are standard classes we simply hadn't registered.
Filled them (safe/minimal bodies; missing them aborted the whole app):
- `org.kwis.msp.media.BaseClip.setBuffer([BI)Z` — feed the buffer as the
  clip's SMAF data like putData. 미궁미술관살인사건 BLACK → T3 (in-game story).
- `org.kwis.msp.lwc.Component.repaint()V`/`(IIII)V`, `getX/getY/getWidth()I`;
  `ContainerComponent.validate()V`; `AnnunciatorComponent.layout()V` — LWC
  widget geometry/paint isn't wired to the framebuffer, so these are no-ops
  /zeros, but registering them lets LWC apps run. 질풍노도17대1 BLACK → T3
  (story), 뮤_흑기사편 boot-error → T3 (story). 해적왕2007 gets past the LWC
  cascade but then hits "jump native address is null" (same open bucket as
  주타이쿤2). LWC is still non-rendering; these just stop the aborts.
- `org.kwis.msp.media.Player.resume(Clip)Z` — mirror the existing Clip
  play/stop overloads (start the clip's player). Clears the crash in
  미니게임파티. 31-game regression unchanged; clippy clean.

### "jump native address is null" cluster — tolerance rejected (2026-08-04)

~6-7 games (다크슬레이어2, 삼국장군전, 마스터오브소드2, 맞고삼국대전,
미니러비, 주타이쿤2, 해적왕2007) abort in `interface.rs` when a
`java_jump_*`/`call_native` trampoline gets `address == 0` — the game
dispatches to a method whose native body pointer resolved to 0. This is a
shared *symptom*, not one cause: the triggers differ (a `DataBaseRecordException`
recovery path after a missing save in 주타이쿤2; `Class.forName`/
`ClassLoader.loadClass` reflection in 다크슬레이어2/삼국장군전/마스터오브소드2;
`Object.wait` in 미니러비; a bare `<init>` in 맞고삼국대전). Making the null
jump a no-op returning 0 was tried and **reverted** — it is load-bearing:
주타이쿤2 froze static, 미니러비 started panicking, and the reflection games
just moved to NPE/`Invalid memory access; address: 0`. The real fix needs
KTF-dispatch RE (why `get_java_method`/vtable resolves a method whose
`fn_body` is 0 on these paths — likely related to the 놈3 index-dispatch
mystery). Do not re-try the tolerance approach.

### In-play crash sweep (2026-08-04)

Aggregating crashes during the 30s input scenario:
- **`org.kwis.msp.lcdui.Jlet.getCurrentJlet()`** was missing (only `getActiveJlet`
  existed) — added as the same impl (returns the `currentJlet` static). Clears
  대박투어타이쿤's crash; it now runs the full scenario.
- **`Allocation failure at net/wie/EventQueue.getNextEvent`** (리듬페스티발,
  메이플스토리_도적편, and any game that plays long enough): root-caused
  2026-08-05 with allocator/heap instrumentation (all reverted). It is **not a
  leak** — it is **heap-header corruption**:
  - Not a Java-object leak: with a periodic GC the live-object set is bounded
    (~229 objects) yet the OOM still fires.
  - Not a raw-alloc leak: instrumenting `Allocator::alloc/free` showed only
    ~1.5 MB net-allocated at the failure.
  - Walking the `ListAllocator` heap at the failure found a block whose header
    word had been overwritten with `0x0000ffff` (a white RGB565 pixel): its
    `size()` becomes `0xffff` (65535, not 4-aligned), so the free-list walk
    lands mid-word, reads garbage (`0x7bfffdff`, in_use=true, ~2 GB) as the next
    header, and can no longer reach the free space past it — every later alloc
    that needs the list region fails.
  - Fully pinned with a guest-store watchpoint (2026-08-05, all reverted): the
    corrupting store is the **game's own blit at `pc=0x1aee2`** (deterministic
    under the virtual clock) doing 32-bit stores of RGB565 pixels
    (0xce9f…0xffff) that run **4 bytes past the end of a 31417-byte buffer**
    (user 0x4014b244, block ends at 0x40152d04) into the next block's header.
    The buffer is odd-sized → a game `MC_knlAlloc`, not one of our (always
    even) image/framebuffer buffers. So this is the **game overflowing its own
    heap buffer**; it ran on real handsets because their allocator left slack
    after the block, whereas our `ListAllocator` packs a header+canary
    immediately after. NOT `FrameBuffer::write` (0 oversize write-backs).
  - A trailing-guard-slack experiment (256 B after every block) was **rejected**:
    it removed the Allocation-failure but shifted the whole heap layout, so the
    game corrupted a different header and crashed at startup with "Invalid
    allocation header" instead. Do NOT re-try GC or naive guard padding.
  - **Fixed 2026-08-05 with a corruption-resilient heap walk** (`ListAllocator::
    find_address`): every well-formed block size is a multiple of 4, non-zero,
    and in-bounds, so a header that fails `is_plausible_size` has been scribbled
    over (its size and in-use bit are both just pixel bytes — the in-use bit is
    whatever colour the pixel was, so it can't be trusted either). Such a header
    is rebuilt as a *free* block spanning up to the next in-use block — located
    by a canary-validated forward scan (`find_next_inuse_boundary`) — or the heap
    end, and the repaired header is written back so later walks stay in sync. The
    canary scan preserves any genuine in-use block after the corruption; the
    block at the corrupt header is unrecoverable anyway (the old walk crashed on
    it), so reclaiming it as free is strictly more resilient. Verified: 리듬페스티발
    now runs the full 60 s scenario (9 header repairs, 0 Allocation-failure)
    instead of crashing ~10 s in; unit tests cover the free-tail, in-use-bit, and
    stop-at-in-use cases. The repair is a one-time cost per corruption (the header
    is rewritten valid), and in practice the scan finds a nearby in-use block so
    it stays cheap.
- **KTF DB record-info + GetContext filled in** (2026-08-26, user report): an app
  user's screenshot showed 데몬헌터 dying at startup with
  `Unimplemented: 10: MC_dbGetNumberOfRecords`. Implemented
  `MC_dbGetNumberOfRecords` / `MC_dbGetRecordSize` for KTF's single-record
  stream-handle model (count = mirror non-empty ? 1 : 0; size = mirror length —
  games call these right after open to tell "is there a save?"), and wired KTF's
  `MC_grpGetContext` slot to the existing `graphics::get_context` impl (it was a
  stub; LGT already used the real one — this was also 에픽크로니클2's crash). A
  KTF-wide 8s sweep found 데몬헌터 as the only boot-time caller. 데몬헌터 now boots
  past both layers and renders its notice dialog, then hits the known `address 0`
  bucket below (separate deep issue).
- **데몬헌터 fully playable** (2026-08-26, follow-up to the record-info fix): four
  more layers, each pinned by disassembling client.bin (loaded at IMAGE_BASE
  0x100000) against runtime traces:
  - The input-triggered `address 0` crash was the game dereferencing the result
    of `MC_dbOpenDataBase("Config.dat", mode 1)` without checking for -12. KTF's
    open treats a missing DB as an openable empty one: added
    `open_database_ktf` (mode-1 open of a missing DB returns an empty handle
    instead of M_E_NOENT; LGT keeps the strict behaviour — 제노니아 probes with
    open and handles the -12).
  - `read_packaged_database` only looked at jar classpath resources, but KTF
    archives ship preloaded DBs as top-level `P/<name>` files mounted on the
    virtual filesystem — added a filesystem fallback so Config.dat/Save0.dat
    etc. are visible as packaged databases.
  - `MC_dbExists` (KTF slot 16) actually returns the WIPI-standard 0/-12, not a
    1/0 boolean (the old guess made 데몬헌터 loop on its "restart the app"
    screen forever), takes an out pointer it fills with `{0, 0, record size}`
    (word 2 feeds the game's buffer allocation directly — guarded to only write
    when the argument plausibly points at memory, since boot-time call sites
    pass small flags there), and considers packaged databases.
  - `MC_dbGetNumberOfRecords` takes a database *name*, not a handle (데몬헌터
    asks about "Patch"); reimplemented name-based with a handle-magic sniff.
  - `MC_grpGetContext`: the third argument is an out pointer — struct-valued
    attributes (ClipIdx/OffsetIdx) write the struct through it. The game polls
    the clip every frame during stage loading and never finished while the op
    was unsupported. (Superseded by upstream's implementation in the 2026-09
    sync, which writes every attribute through the out pointer.)
  Result: boots → title ("PRESS 이어하기 KEY") → stage load ("루베르전초기지") →
  in-game play with HP/MP HUD and a moving player character. 31-game
  regression unchanged.
- Still-open buckets hit here: `address 0` family (보글보글, 화장빨인생, 놈ZERO,
  하이브리드 — see the jump-native cluster above), `Invalid allocation header`
  (LGT_KBO프로야구2009), an ambiguous high `LGT WIPIC SVC id 901` (슈퍼액션히어로3,
  likely a garbage dispatch like the 2000 case — not mapped). 미니게임씨네마's
  missing timer method (recorded here earlier as `TimerTask.cancel()Z`) was
  actually `java.util.Timer.cancel()V`; both it and `TimerTask.cancel()Z` are now
  implemented RustJava-side (Timer.cancel terminates the timer thread + clears
  pending tasks), so 미니게임씨네마 runs the full scenario.
- Input-triggered crashes: 일지매_영웅전기/현영맞고_2006 panic after menu
  entry; LGT_KBO프로야구2009 corrupts the allocator on first keypress
  ("Invalid allocation header"). SKVM `WieAudioClip.close` double-close panic
  (노리타이쿤, 더팜1, 드래곤나이트EX) fixed in this change set — 노리타이쿤/
  드래곤나이트EX now reach T3.

- SK-VM 3D package `m` (2026-11-05): `m.V3` (public x/y/z), `m.A3` (3x4 affine,
  cells m00..m23, fixed point 4096 = 1) with ident/set/mul/trans, and
  `m.XO_World` with sin/cos (a 4096th of a circle), getViewTrans (look-at),
  rotY/rotZ answered exactly; the renderer half (loadMBAC/MTRA/BMP, setVram,
  setView, setClip, setPosture, getMaxFrame, draw, dispose) keeps nothing and
  draws nothing. 크레이지버스 died in its Canvas class initializer on the
  missing `m/V3`; it now reaches its menus and game (SK-VM 82 to 83 of 90).
- SK-VM `Graphics2D.drawImage` DRAW_AND/DRAW_OR combine source and
  destination channel by channel instead of being skipped.
- WIPI-C file block (2026-11-05): MC_fsRename (copy then remove), MC_fsMkDir /
  MC_fsRmDir (a `.wie-dir` marker so the directory exists and has attributes),
  MC_fsList (empty listing) on upstream's file storage, where they were stubs
  (리얼싸커2009 renames its save into place).

- MIDP 2.0 images (2026-11-05): `Image.createRGBImage([IIIZ)`, `Image.createImage(Image, x, y, w, h,
  transform)`, `Image.getRGB([IIIIIII)`, and `Graphics.drawRegion` applies its `Sprite` transform (it
  drew the region untransformed, and placed a RIGHT anchor by the height). `VolumeControl` interface.
  메이플스토리 전사편 J2ME 호환판 reaches its game (SK-VM 83 to 84 of 90; ez-java unchanged).

- WIPI Java `Graphics.setRGBPixels`/`getRGBPixels` (2026-11-05): pixels are 0x00RRGGBB and opaque,
  and the last argument is bytes per line (four a pixel). They were passed as ARGB with alpha
  processing and an element pitch, so every pixel a title wrote came out transparent: 어스토니시아
  ep1-3 draw their whole screen, text included, this way and showed boxes without text or black;
  귀혼무사편 x2 likewise (KTF 300 to 302).

- A paint is clipped to what was asked to be repainted (2026-11-27): `Canvas.repaint(x, y, w, h)` and
  WIPI `Card.repaint(x, y, w, h)` were kept only as "a repaint is pending", and every paint had the whole
  display as its clip. `Display` now keeps the rectangle around the requests made since the last paint
  (`repaintX/Y/Width/Height`; one without a size, or a paint for the host, is all of the display) and
  intersects the clip with it, and `CardCanvas` hands that clip on to each card from the card's origin.
  월드장기체스 (LGT) tells its own `repaint(60, 138, 120, 46)` from the others by `getClipWidth()` in
  `paint` and never left its logos. Titles that draw past what they ask for no longer show it: 미니게임츄리닝
  (SK-VM, `repaint(56, 0, 128, 336)`) lost the sprites it parks beside its 128 pixel column, and
  메이플스토리 법사편, 헬로우닌자 keep to their 196 and 296 pixel high areas. Of 202 titles 37 changed
  frames against a build with the same class layout; 26 of those only ever ask for all of the display,
  so what changed for them is timing.
- LGT: a method without a body runs the receiver's (2026-11-27). `java_get_interface_dispatch_table`
  answers with the interface's own method table for a receiver whose class is wie's, and those entries
  were the abstract methods themselves, which threw `AbstractMethodError` (월드장기체스 calling
  `Enumeration.hasMoreElements` on what `Vector.elements` returned, in `paint`). Such a method now
  invokes the method of that name on the class of what it is called on; without a receiver, or where
  that class has none either, it throws as before.
- `MC_knlAlloc` answers a cleared block (2026-11-27), as `MC_knlCalloc` did. The C heap here is the
  one the Java runtime frees into as well, so a new block could hold what a freed object left. 테트리스2006
  (KTF) allocates the record of its drawing surface (0x54 bytes), sets most of it and reads the
  translation and the destination offset it never set: they were the characters of a freed string
  ("jar:file…"), its clip came out empty, every draw of its own blitter left at the clip test and the
  screen stayed black from the logo on. It draws now. Its archive carries a 176x220 and a 240x176
  layout and picks the second on any taller display, so at 240x320 its menus are right and its board
  is not: a title for the size it declares.
- `MC_mdaClipCreate` with a buffer size of 0 answers null (2026-11-27). 슈퍼리얼_테니스 (KTF) asks for
  `s/serv_smash.mmf` where its archive has `s/serve_smash.mmf`, so that sound has no data and no size;
  playing it creates a clip of size 0, and with a clip in hand the title read the data through the
  null handle (a fault at address 0 on the first serve). Its own code takes a null clip as "Track
  alloc fail" and returns, and it creates its placeholder clip with a size of 1, not 0. It plays
  on past the serve now. Of the 117 KTF and LGT C titles that create clips in a 40 second run it is the
  only one to ask for size 0.
- `MC_grpDrawString` drew 10 pixels too high on both carriers since the 2026-11-04 upstream merge
  (2026-11-27). Upstream moved its baseline correction into the shared `draw_text` primitive
  (`y - FONT_SIZE`) while this tree already converts in the callers (KTF baseline to cell top, LGT cell
  top as given) and its canvas starts the ink at `y`, so the two stacked. A title that clips a line to
  its own height lost the text whole: 에픽크로니클PE (KTF) clips each menu label to its 12 pixel
  button and each dialogue line to its row, and showed empty buttons and empty dialogue boxes. The
  evidence above (2026-09-28) reads true again: 테일즈위버 이스핀편's "OK" is back inside its button,
  바이오크로니클's dialog title below the header border, 메이플스토리 도적편 (LGT) clear of its icon.
  The shared primitive takes the cell top and nothing else. The baseline test now also requires the
  rows above the cell to stay empty, which the stacked shift fails.
- `MC_grpGetStringWidth` measures a two-byte character whole when the length stops on its first byte
  (2026-11-27). 테일즈위버 이스핀편 (LGT) wraps its notice by measuring the paragraph one byte more at
  a time (`1, 2, 3, …`, with `strlen` as the bound and no look at the bytes themselves) and breaks the
  line one byte before the first length that does not fit. That only ever lands between characters if
  the first byte of a character already weighs as much as the character; measured as half a cell, the
  break fell through the middle of one and the halves drew as unknown glyphs on both lines
  ("별도의 □" / "□□□ 발생하지"). The decoded text is unchanged for a length that ends on a character.
- `MC_GrpContext` is laid out per carrier (2026-11-27). The record belongs to the title, which may
  read it instead of asking `MC_grpGetContext`: 크로이센 sets `MC_GRP_CONTEXT_ALPHA_IDX` to 0xff and
  its own blitter then takes the opacity straight from the record. The two builds of that one title
  read different offsets — the LGT build the byte at 0x18, the KTF build the word at 0x20 — and the
  KTF binary reserves 0x40 bytes for the record where the LGT shape needs 0x34. KTF keeps the clip
  and the offset as `M_Int32` (mask 0x00, clip 0x04, foreground 0x14, background 0x18, transparent
  0x1c, alpha 0x20, offset 0x24, pixel operation 0x2c, then parameter, reserved, font, style); LGT
  keeps them as 16-bit fields (alpha 0x18). With the LGT shape on KTF the title read our pixel
  operation pointer, 0, as its alpha: every blended draw came out as background × 255 / 256, which
  left the dialogue text a shade off its panel, the logos faint and the sprites missing. Each
  platform now declares its layout through `WIPICContext::graphics_context_layout` and the graphics
  calls read and write the record through it; the values kept are the same on both. Three more KTF C
  titles of the 78 changed with it, all for the better and none of them told apart by the sweep's
  status: 헬싱 (white logo screen, story subtitles and the red bands of its menu, all absent before),
  액션히어로3D (title logo, combo counter and item bar) and 폴라폴리2007 (cell outlines). The 79 LGT
  titles are byte-identical.
- A KTF draw is measured from the context's origin (2026-11-27). `MC_GRP_CONTEXT_OFFSET_IDX` sets "the
  origin of the relative coordinates" and the record kept it, but no KTF draw read it back: the
  point a title passed was taken as the destination's own. 액션히어로3D lays its screen out that way —
  the status panel is painted at (0, 0) with the origin at (0, 237), the combo counter at (0, 0) with
  the origin at (0, 37) and each menu from the corner of its own box — so the panel covered the top
  of the screen, the bottom strip kept the loading screen's last frame under the item icons and the
  menus sat in the top-left corner. Every draw that takes a context now adds the origin to its point
  (`MC_grpCopyArea` to both of its points, which are in the same framebuffer); the clip stays in the
  destination's coordinates, which is what that title's menus need (their clip is set once, before
  the origin moves) and what the LGT draws already did. Of the 78 KTF C titles only that one sets an
  origin other than zero: the other 77 are byte-identical.
- A KTF draw is written the way the context's alpha and pixel operation have it (2026-11-27). The
  record kept both and no KTF draw read either back. `MC_GRP_CONTEXT_ALPHA_IDX` runs from 0 (the
  draw leaves what is there) to 255 (it replaces it), and setting it "also sets the pixel operation
  and its parameter"; so `MC_grpSetContext` now marks the record's operation as the alpha one and
  the draws blend by the alpha for as long as that is the context's operation. A record that was
  only zeroed, or one whose title put the operation back to none, draws as it is. 겟앰프드's intro
  swept opaque white bars over the screen instead of a sheen, 폴라폴리2007's rule sheet hid the board
  under it, and the fades of 메이플스토리 and 크로노스윙 went black in one step; kbo프로야구2009,
  다크사이드스토리m and 티어즈오브메탈 draw a panel or a highlight a little short of opaque, which
  now shows as a tint. Six of the 78 KTF C titles changed in the frames the sweep keeps.
  `MC_GRP_CONTEXT_PIXELOP_IDX` holds a function of the title's: "the value this function returns is
  what every drawing function finally writes". It is called as `(pixel being written, pixel already
  there, MC_GRP_CONTEXT_PIXELPARAM1_IDX)`, which the four titles that use one agree on — each
  compares its first argument with its own key colour and answers the second for it. 랩업만이살길 and
  럭키당구 colour their bitmap fonts that way (the glyphs were solid blocks of the key colour: green
  boxes over every line of 랩업만이살길's text), 액션히어로3D blends its menu panel with the alpha it
  packs into the parameter, and 헬싱 passes every draw through one that fades the screen. The last
  two never call `MC_grpSetContext` for it; they store the pointer in the record themselves, so a
  trace of the calls finds only the first two. A draw under such a context is painted twice over the
  part of the destination it can reach, once on black and once on white, the rows are put back, and
  the operation is asked about every pixel that came out the same both times. Text is antialiased
  here, so a pixel at a glyph's edge comes out differently: its coverage is what the white did not
  show through, the operation is asked about the whole colour, and the answer is mixed over what is
  there by that coverage (asking only about fully covered pixels left 헬싱's subtitles as scattered
  strokes). The calls run as guest code inside the draw, which is the cost: 헬싱 takes 1.8 CPU
  seconds for a virtual minute instead of 0.7, 랩업만이살길 2.5 instead of 1.7, 럭키당구 3.9 instead
  of 3.5 and 액션히어로3D 1.9 instead of 1.7; the other 74 KTF C titles keep their frames and their
  sweep status. The transparent pixel,
  XOR mode and style of the context are still not applied.
- An LGT draw blends by the context's alpha (2026-11-27). The LGT draws are their own
  implementation over the same primitives and passed none of the context's alpha on. Twenty of the
  79 LGT C titles set `MC_GRP_CONTEXT_ALPHA_IDX`, twelve of them to something short of opaque.
  Setting it now marks the record's operation as the platform's blend and copies the alpha into the
  parameter, as on KTF; the titles agree with that reading where they can be told apart — 크로이센
  puts the alpha, then the parameter, then the operation back after a fade, and 게임빌2010슈퍼사커
  clears the operation before it sets an alpha, never after. A record whose operation is none, a
  title's function or XOR draws as before. Five titles change: 테라-영원의혼돈's publisher logo was
  hidden under the white rectangle that fades it in, 메탈슬러그 서바이벌's and 테일즈위버
  이스핀편's notice boxes and 창세기전3ep1's copyright strip are tinted panels instead of solid
  ones, and 게임빌2010슈퍼사커's menu gets its translucent bar. The titles that blend in their own
  blitters (메이플스토리 도적편, 일지매영웅전기2, 데몬헌터, 크로이센) read the alpha from the record
  themselves and are unchanged; the sweep status of all 79 is unchanged.
  One LGT title installs functions of its own: 몬스터마스터 sets `MC_GRP_CONTEXT_PIXELOP_IDX` after
  every alpha. Its three functions take their arguments the other way round from the KTF titles —
  `(pixel already there, pixel being written)`: each answers its first argument when the second is
  its key colour, and its second when its alpha is 255. They are not called yet (the title stops at
  its network certificate dialog either way, drawn as before); calling them the KTF way would leave
  that dialog blank.
- The device has a volume, and a volume of 0 is silence (2026-11-28). Every volume call was a stub
  that answered 0: 223 of the 595 titles call one (112 KTF, 53 LGT, 58 SK-VM). There is now one
  device volume, 0 to 100 and 100 until a title sets it, behind `MC_mdaGetVolume` /
  `MC_mdaSetVolume`, `MC_mdaClipGetVolume` / `MC_mdaClipSetVolume` (the specification lets clips
  share one volume source), `OEMC_mdaGetDefaultVolume`, `org.kwis.msp.media.Volume.get` / `set` and
  `com.skt.m.AudioSystem.getVolume` / `setVolume` (in tenths). A getter has to answer before a
  setter can be believed: the Com2uS titles (미니게임천국, 액션퍼즐패밀리, 붕어빵타이쿤3, …) read
  the volume of a scratch clip once and set it on every clip they play, so they were setting the
  stub's 0. Only silence reaches the output. While the volume is 0 nothing is played, what was
  playing stops, and a repeating clip starts again when the volume is raised. Titles turn their
  sound off this way and go on calling play: 드래곤로드 sets 70 on a clean start and 0 with the
  sound switched off in its save, then plays its title music either way; 데몬헌터 sets 0 on each
  clip before playing it; 리듬페스티발 plays a clip at 0 to time the handset for its sync
  calibration. All three were audible. Levels between are kept and answered but not applied: the
  titles set 40 to 60 for the most part, some 20, and the SK-VM titles disagree about the scale
  (엑스피드스노보드 assumes a maximum of 5, 노리타이쿤 starts from 50), so applying them would
  make most titles quieter than now by an amount nobody has heard. Mute state stays a stub on
  purpose: about thirty LGT titles call `MC_mdaSetMuteState(6, 1)` at start as boilerplate, on a
  source that is not the game's. Frames and the number of play calls of all 223 titles are
  unchanged.

Keep this document updated in the same change set as the implementation work
it describes.
