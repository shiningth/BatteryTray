# 支持的设备

[English](../en/devices.md) · [Русский](../ru/devices.md) · **中文**

[BatteryTray](../../README.zh-CN.md) 可在 Windows 10/11 和 macOS 13+ 上显示无线耳机、鼠标、键盘、手柄、AirPods 和其他蓝牙设备的电量：Windows 上显示在时钟旁，Mac 上显示在菜单栏中，并在电池耗尽前提醒你。游戏设备通过它们自己的 2.4 GHz 接收器读取，使用的是厂商软件所用的同一协议，因此不需要 Razer Synapse、Logitech G HUB、SteelSeries GG、HyperX NGENUITY、Corsair iCUE 或 ASUS Armoury Crate。

下面列出的设备在 Windows 和 macOS（Apple 芯片和 Intel）上都能使用，标有 *仅 Windows* 或 *仅 macOS* 的行除外。

**状态**

- ✅ **已测试**：已在真实设备上确认可用，由开发者或用户测试。
- **支持**：按设备自己的协议读取，与厂商软件的读取方式相同（见[工作原理](how-it-works.md)），因此预期和已测试的设备一样可用。如果你的设备不行，请[提交 issue](https://github.com/qu1ncky/BatteryTray/issues) 并附上日志。

目录：[耳机](#耳机) · [鼠标](#鼠标) · [键盘](#键盘) · [手柄](#手柄) · [蓝牙、Apple、手机及其他](#蓝牙apple手机及其他) · [部分设备说明](#部分设备说明) · [设备不在列表中？](#设备不在列表中)

## 耳机

| 设备 | 连接方式 | 状态 |
|---|---|---|
| **Razer Barracuda X**（2022） | USB-C 2.4 GHz 接收器 `1532:0550` 或 `1532:0552` | ✅ 已测试 |
| **Razer** BlackShark V2 HyperSpeed、BlackShark V2 Pro（2020 和 2023）、BlackShark V3、BlackShark V3 X HyperSpeed、Kraken V4 / V4 Pro、Kraken Kitty V3 Pro、Barracuda Pro | 接收器或数据线 | 支持 |
| **Logitech G** G533、G535、G633 / G635 / G733 / G933 / G935、G PRO / PRO X Wireless、G PRO X 2 LIGHTSPEED、G PRO X 3 LIGHTSPEED、G522 LIGHTSPEED、G930 | 接收器 | 支持 |
| **ASTRO** A50（Gen 4、Gen 5）、A50 X、A20 X | 基座、发射器或数据线 | 支持 |
| **SteelSeries Arctis Nova 5** | 接收器 `1038:2232` | ✅ 已测试 |
| **SteelSeries Arctis** 1、7、9、Pro Wireless、7+、Nova 3P、Nova 7（7X、7P、Gen 2）、Nova Pro Wireless、Nova Pro Omni、Nova Elite、GameBuds | 接收器或基座 | 支持 |
| **HyperX Cloud III Wireless** | 接收器 | ✅ 已测试 |
| **HyperX** Cloud Alpha Wireless、Cloud Alpha 2 Wireless、Cloud II Wireless、Cloud II Core Wireless、Cloud III S Wireless、Cloud Flight、Cloud Flight S、Cloud Stinger 2 Wireless、Cloud Stinger Core Wireless（PlayStation 和 DTS 接收器） | 接收器 | 支持 |
| **Corsair HS80 RGB Wireless** | 接收器 | ✅ 已测试 |
| **Corsair** Void 系列、HS70、Void v2 / Virtuoso MAX / HS80 MAX Wireless、Virtuoso、Virtuoso XT / SE | 接收器或数据线 | 支持 |
| **ASUS ROG** Pelta、Delta II、Cetra True Wireless SpeedNova、Cetra Open Wireless、Strix Go 2.4 | 2.4 GHz 接收器 | 支持 |
| **Audeze** Maxwell / Maxwell 2、AKG N9 Hybrid、Skullcandy PLYR / Crusher PLYR 720、**Alienware** AW920H、**EPOS** H3PRO Hybrid、Fractal Design Scape、MOONDROP GM01 Pro | 接收器或数据线 | 支持 |
| **JBL Quantum** 350 / 360 / 520 / 610 / 650 / 810 / 850 / 910 / 950 Wireless | 接收器或数据线 | 支持 |
| **Jabra**：使用 Link 380 / 390 适配器的耳机，用数据线连接的 Evolve2 65 Flex 和 Evolve3 75；**Poly**：使用 BT600 适配器的 Voyager UC 耳机 | USB 适配器或数据线 | 支持 |
| **Sony** INZONE H5、INZONE H9 II、INZONE Buds、PULSE 3D；**MCHOSE** X9、V9 Pro、V9 Pro 2；FIFINE HT6；VGN OMNISOUND；Lenovo Wireless VoIP | 接收器 | 支持 |
| **ATK** N9 Pro、N9 Ultra | 2.4 GHz 接收器 `373B:11CB`、`373B:1204`，仅 Windows | 支持 |
| 蓝牙耳机 | 蓝牙 | 见[蓝牙](#蓝牙apple手机及其他) |

## 鼠标

| 设备 | 连接方式 | 状态 |
|---|---|---|
| **Razer** Viper Ultimate / V2 Pro / V3 Pro / V4 Pro / Mini SE、DeathAdder V2 Pro / V3 Pro / V3 HyperSpeed / V4 Pro、Basilisk Ultimate / V3 Pro / V3 Pro 35K / V4 Pro / V4 HyperSpeed / X HyperSpeed、Naga Pro / V2 Pro / V3 Pro、Cobra Pro / HyperSpeed、Pro Click（Mini、V2）、Lancehead、Mamba、Orochi V2、Atheris 等，约 45 款 | HyperSpeed 接收器或数据线 | 支持 |
| **Logitech** 鼠标及其他 HID++ 设备：MX Master、MX Anywhere、MX Ergo、G Lightspeed 系列、M 系列等 | Unifying、Bolt、Lightspeed 或 Nano 接收器，或数据线 | 支持 |
| **SteelSeries** Aerox 3 / 5 / 9 Wireless、Aerox 3 Wireless Gen 2、Prime Wireless、Prime Mini Wireless、Rival 3 Wireless（及 Gen 2）、Rival 650 Wireless | 接收器或数据线 | 支持 |
| **HyperX** Pulsefire Haste 2 Wireless / Core / Mini、Pulsefire Haste Wireless、Pulsefire Dart | 接收器或数据线 | 支持 |
| **Corsair** Dark Core RGB Pro / Pro SE、Scimitar Elite Wireless、Ironclaw、Harpoon、Sabre RGB Pro、M65 Ultra、M75 / M75 Air、M55、Nightsabre、Darkstar、Katar Pro Wireless | SLIPSTREAM 或自带接收器，或数据线 | 支持 |
| **Corsair** Sabre v2 Pro Wireless（Ultralight、MG、CF） | 接收器或数据线 | 支持 |
| **ASUS ROG** Chakram / Chakram X、Gladius II / III Wireless（及 AimPoint）、Harpe Ace（Aim Lab、Extreme、Mini）、Harpe II Ace、Keris Wireless（及 AimPoint）、Keris II Ace / Origin、Pugio II、Spatha X、Strix Impact II / III Wireless、Strix Carry；TUF Gaming M4 Wireless、TX Gaming Mini 等 | 自带接收器、ROG Omni Receiver、SpeedNova 8K 接收器或数据线 | 支持 |
| **Attack Shark R3** | 2.4 GHz 接收器 `3151:402D` | ✅ 已测试 |
| **AJAZZ AJ179 Pro** | 2.4 GHz 接收器 `3151:402D` | ✅ 已测试 |
| 其他基于 Rongyuan 平台的鼠标：**Attack Shark**、Akko、MonsGeek 等，88 种接收器型号 | 2.4 GHz 接收器 | 支持 |
| **Attack Shark V3 Pro** | 2.4 GHz 接收器 `1D57:FA60`，充电底座 | ✅ 已测试 |
| 其他使用 Xenta 接收器的鼠标：**Attack Shark** X11、X11 SE、X11 Pro、X3、X3 Max、X3 Pro、X1、X6 / R1、V3、V6、X8 Pro、X8 SE、X8 Plus、G3 Pro；**FURYCUBE** F1、F1 Pro、F3、G3、G9、G9 PRO、G11、G13S；**Delux** M600 Pro / M900 Pro / M900 Mini；**Inphic** IN6 / IN6 SE、IN9 / IN9 Ultra / In9 Pro、IN10 / IN10 MAX、INX；**MAMBASNAKE** M3；**IO** Nova SE | 2.4 GHz 接收器 `1D57:FA60` 或 `1D57:FA65`，或数据线 | 支持 |
| **VXE / VGN** R1 PRO / PRO MAX、R1 SE / SE+、Dragonfly R1、Dragonfly F2 / F2 Ultra+ | 2.4 GHz 接收器或数据线 | 支持 |
| **ATK A9 Ultra Max 2.0** | 2.4 GHz 接收器 `373B:11FE` | 支持 |
| 使用其 1K、8K 和 NearLink 接收器的其他 **ATK** 鼠标（X1、A9、F1、U2 系列等）、ATK ZERO、VXE R1 NK | 2.4 GHz 接收器；X1 Pro Max、A9 Plus、A9 Ultimate、A9 Mini+、F1 Ultimate 2.0 也可用数据线 | 支持 |
| 使用 CompX 协议的鼠标：**Lamzu** Atlantis / Thorn、**Scyrox** V8 / V8S / V6、**Pulsar** X2 V2 和 CrazyLight 8K 接收器、**G-Wolves** HTX Ultra 及其 8K 接收器、Kysona M600、Hitscan Hyperlight、Cougar Revenger Pro、Dareu A950 Wing / EM901X、HECATE G5M PRO、CHERRY XTRFY、GravaStar、Redragon M916 Pro / M991、ARDOR GAMING Phantom PRO V2、**Endgame Gear** XM2we / OP1we | 2.4 GHz 接收器或数据线 | 支持 |
| 使用 **Areson** 接收器 `25A7:FA7C`（Redragon M693、Fantech Helios Go XD5 以及其他以各自品牌出售的鼠标）和 `25A7:FA07` / `FA08`（Redragon M915RGB-WL、M913）的鼠标 | 2.4 GHz 接收器或数据线 | 支持 |
| **Ardor Renegade** | 2.4 GHz 接收器 `25A7:FA4A` | ✅ 已测试 |
| **AJAZZ T520 Max** | 2.4 GHz 接收器 `A8A5:2266` 或数据线 `A8A4:2266` | ✅ 已测试 |
| 使用接收器 `A8A5:2255` 的鼠标：**AJAZZ** AJ139 V2 MC、K-Snake X11、Noir M2-NEX、MCHOSE G7 Pro；**MCHOSE G3 V2**（`3837:4245`） | 2.4 GHz 接收器或数据线 | 支持 |
| **Glorious** Model O / O- / D / D- Wireless、Model O PRO、Series One PRO、Model O 2 PRO / D 2 PRO（及 4K/8KHz 版）、Series 2 PRO | 2.4 GHz 接收器或数据线 | 支持 |
| Aurora 世代的 **LAMZU** 鼠标：Maya X、Maya、Inca、Tachi、Paro、Thorn、Atlantis OG Champion、Atlantis Mini、Orcus 等 | 2.4 GHz 接收器（1K、8K）或数据线 | 支持 |
| **WLmouse** Beast X（Pro、Mini、Max、V2）、Beast G、Beast Miao、Huan、Strider、Ying、Sword X；**G-Wolves** Fenrir、HTX、HTS、HSK、HTR、HT-S2 系列；Arbiter Studio Akitsu；Attack Shark R5 Ultra / R6 / R8；CRDRAKO KO-ONE；LunaFury LUNA33 / TYPE33 | 2.4 GHz 接收器或数据线 | 支持 |
| **MCHOSE** A5 Pro / Pro Max、L7、M7、A7、K7 及其 V2 / V3 / Pro / Ultra 版本、A5 V2 / V3、K5、R7 Ultra、V7、G3 V3 | 2.4 GHz 接收器或数据线 | 支持 |
| **Keychron** 使用 Link 接收器的 M1 – M7、使用 4K Link 的 4K 鼠标、使用 Ultra-Link 8K 的 8K 鼠标（M5 8K、M6 8K 等）、Nape Pro | 2.4 GHz 接收器或数据线 | 支持 |
| **Pulsar** X2 V3、X2 V3 eS，以及使用相同接收器的 Xlite V4 / X3 | 2.4 GHz 接收器或数据线 | 支持 |
| **VAXEE / ZYGEN** XE、XE-S、XE V2、AX、E1、NP-01、NP-01S；**Ninjutso** Sora V2、Ten / Ten Air；Sprime PM1；**Endgame Gear** OP1w 4k / XM2w 4k；**Cooler Master** MM712 / MM731；**ZOWIE** EC1-CW / EC2-CW / EC3-CW；ROCCAT Kone Pro Air；**Finalmouse** UltralightX | 2.4 GHz 接收器或数据线 | 支持 |
| **Rapoo** VT 游戏鼠标（VT0 – VT9 系列，约 70 款）；使用 8K 接收器的 **Incott** G23、G23 V2、G24、Ghero、Zero 29 / 39 | 2.4 GHz 接收器或数据线 | 支持 |
| Machenike L7、Darmoshark M3 / M3S / M3S Pro、MSI VERSA 300 ELITE WIRELESS 和 CLUTCH GM31 LIGHTWEIGHT WIRELESS、AJAZZ AJ179、AULA SC580 和 X9 Ultra / V9 Max+、Akko V9 Dash Pro / Dash V9 Ultra、Delux M800 Pro、DAREU A980 Pro、Royal Kludge MG6 Pro、Niceboy MW400、使用 Sinowealth 接收器 `258A:002F` 的鼠标（Redragon M602-KS 等） | 2.4 GHz 接收器或数据线 | 支持 |

## 键盘

| 设备 | 连接方式 | 状态 |
|---|---|---|
| **Attack Shark X82 PRO HE** | 2.4 GHz 接收器 `3151:5026` | ✅ 已测试 |
| **Razer** BlackWidow V3 Pro / V3 Mini / V4 Mini / V4 TKL HyperSpeed、BlackWidow V4 Low-Profile（及 TKL）HyperSpeed、DeathStalker V2 Pro（及 TKL）、Pro Type Ultra / Ergo、Joro | 接收器或数据线 | 支持 |
| **Logitech** MX Keys、K 系列、G Lightspeed 键盘及其他 HID++ 键盘 | Unifying、Bolt 或 Lightspeed 接收器，或数据线 | 支持 |
| **Corsair** K57、K65 Plus、K70 Core TKL、K70 Pro Mini、K100 Air、MAKR 75 | SLIPSTREAM 或自带接收器，或数据线 | 支持 |
| **ASUS ROG** Azoth、Azoth Extreme、Azoth X、Falchion、Falchion RX Low Profile、Strix Scope II 96 Wireless、Strix Morph 96 Wireless | 自带接收器、ROG Omni Receiver 或数据线 | 支持 |
| 其他基于 Rongyuan 平台的键盘：**Attack Shark**、Akko、MonsGeek 等 | 2.4 GHz 接收器 | 支持 |
| 使用 CompX “BY” 接收器的键盘：**MCHOSE**（K99 V2、G75 Pro、X75、G87、K87 等）、**AULA**（F75、F75 Max、F87 Pro、F99）、**VGN**（V98 Pro V3、V87 V2、N75 V2、V108）、**iLovBee** B75、Redragon Horus Pro | 2.4 GHz 接收器（`3554:FA09`、`3554:FB40`、`41E4:2001`、`258A:024F`、`258A:01BB` 等） | 支持 |
| 使用 SONiX 接收器的键盘：**Attack Shark X85**、EWEADN X87、**AJAZZ** AK820 Pro / MAX / Max Plus、EPOMAKER EA75、**AULA** F87 Pro V2 / F99 MAX / F108 Pro 等 | 2.4 GHz 接收器（`0C45:FEFE`、`0C45:FDFD`、`0C45:FEFC`、`05AC:024F`） | 支持 |
| **CHERRY** MX 3.0S Wireless、MX 2.0S Wireless / WL Pro、PIXIU 75；**ATK** V75X、Z87；使用接收器 `320F:5088` 的 **VGN / VXE** S99、V98 Pro、N75 Pro、VXE75、V87；AJAZZ AK992；Attack Shark X98；URX Core75；MCHOSE K87 V3；**Alienware** Pro Wireless Gaming Keyboard | 2.4 GHz 接收器或数据线 | 支持 |
| **Apple 妙控键盘**（2015、2021、USB-C；带触控 ID 和带数字小键盘的型号），*仅 Windows*（macOS 自己会显示它的电量） | 蓝牙 | 支持 |

## 手柄

| 设备 | 连接方式 | 状态 |
|---|---|---|
| 通过蓝牙连接的 **Xbox 无线控制器**（Windows 显示的电量） | 蓝牙 | ✅ 已测试 |
| 通过 Xbox 无线适配器连接的 **Xbox 手柄**，*仅 Windows*（macOS 没有该适配器的驱动） | 适配器 | 支持 |
| 以原厂固件方式通过经典蓝牙连接的 **Xbox 手柄**：Xbox One S（`045E:02E0`、`02FD`）、Elite Series 2（`0B05`），*仅 Windows* | 蓝牙 | 支持 |
| **Sony DualSense**、DualSense Edge、DualShock 4 | 数据线、Sony 适配器；蓝牙需在游戏或 Steam 把手柄切换到完整报告之后 | 支持 |
| **Nintendo Switch** Pro 手柄、Joy-Con，*仅 Windows*（macOS 自己会显示它们的电量） | 蓝牙，需在游戏或 Steam 把手柄切换到完整报告之后 | 支持 |
| 使用 Puck 的 **Steam Controller**（2026）、使用无线适配器的 Steam Controller（2015） | 接收器 | 支持 |
| **8BitDo** Ultimate 2 Wireless、**Flydigi** Vader 5 Pro / Apex 5 / Apex 6、**GameSir** Nova 2 / Nova 2 Lite / Super Nova / Tarantula Pro、BEITONG KP40D | 2.4 GHz 接收器 | 支持 |
| NVIDIA SHIELD Controller（2017） | 数据线 | 支持 |
| macOS 能识别的手柄：Xbox、Switch Pro、MFi 等，*仅 macOS* | 蓝牙 | 支持 |

## 蓝牙、Apple、手机及其他

| 设备 | 连接方式 | 状态 |
|---|---|---|
| **Windows 或 macOS 能显示电量的任何蓝牙设备**：AirPods（左右耳机和充电盒分别显示）、妙控鼠标、妙控键盘、妙控板、蓝牙耳机，以及许多鼠标和键盘 | 蓝牙 | ✅ 已测试 |
| Windows 上的 **AirPods 和 Beats**，左右耳机和充电盒分别显示 | 蓝牙 | 支持 |
| 带标准电池服务（Battery Service）的**低功耗蓝牙设备**：许多鼠标和键盘（Logitech MX、ZMK 键盘以及分体键盘的两半）、追踪器 | 低功耗蓝牙 | 支持 |
| 直接通过蓝牙连接的 **Logitech MX** 鼠标和键盘，*仅 macOS*（Windows 自己会显示它们的电量） | 低功耗蓝牙 | 支持 |
| **iPhone 和 iPad**，*仅 macOS* | USB 数据线；设备需信任这台 Mac | ✅ 已测试 |
| **Android 手机和平板**，*仅 Windows* | “文件传输”模式下的 USB 数据线 | 支持 |
| Windows 显示为电池的 **UPS**，*仅 Windows* | USB | 支持 |
| 报告标准 HID “Battery Strength” 字段的任何 USB 设备 | 接收器或数据线 | 支持 |

## 部分设备说明

- **Razer Barracuda X** 会在电量每变化 1% 时通过接收器发送自己的电量百分比。在它发送之前（程序刚启动时），电量显示为“—”，即“暂不知道电量”。充电时完全没有百分比——耳机的数字只会以固定速度慢慢涨到 100%——所以你看到的是它正在充电、快充满了以及已经充满。
- **Attack Shark / Rongyuan 鼠标**插上数据线后会离开接收器，通过数据线也不报告电量（厂商自己的驱动同样不显示），因此显示为充电中；拔掉数据线后，接收器会报告真实电量。
- **Attack Shark X82 PRO HE** 键盘用数据线充电时仍连接在接收器上，但此时报告的电量比实际高 20–30%，拔掉数据线后又恢复正确。很可能是键盘根据电池电压估算电量，而充电会抬高电压。没有任何信息能说明键盘插着线：接收器的回复不变，也不会出现新的 USB 设备，厂商自己的驱动显示的也是同样偏高的电量。因此数字按原样显示（[#5](https://github.com/qu1ncky/BatteryTray/issues/5)）。
- **AJAZZ T520 Max** 充电时会在电池充满之前就报告 100%，所以充电时只显示充电标志，不显示数字。
- **使用 Xenta 接收器的鼠标**（`1D57:FA60`：Attack Shark、FURYCUBE、Delux、Inphic、MAMBASNAKE、IO）每 2 秒自己发送一次电量；BatteryTray 只是监听，不向它们发送任何内容。插线或放在充电底座上时，它们发送的数字会停住不变，因此这时显示充电标志，鼠标离开充电器几秒后会恢复真实电量。型号由这些消息中的代码区分：代码未知的鼠标会显示为无电量，它的消息会写入日志——请把 `%LOCALAPPDATA%\BatteryTray\log.txt` 中的 `Xenta` 行发到 [Issues](https://github.com/qu1ncky/BatteryTray/issues)，以便添加支持。
- **分档显示的电量**。有些设备只报告少数几档电量，所以百分比按档跳变：较老的 ASUS ROG 鼠标每档 25%，使用 Areson `FA07` / `FA08` 接收器的鼠标和 Ardor Renegade 每档 10%，VAXEE 鼠标每档 5%，Flydigi 手柄有自己的分档；Xbox 手柄只有 4 档（通过 Xbox 无线适配器和经典蓝牙），Switch 手柄有 5 档。Finalmouse 的电量是估算值，带“≈”显示，所有根据电池电压估算的电量也是如此。
- **使用 SONiX 接收器的键盘**不报告是否在充电，所以没有充电标志。
- **多个品牌共用的接收器**。许多廉价 2.4 GHz 接收器在毫不相关的产品中使用相同的 USB ID。使用这类 ID 的设备在第一次回复后才会出现在列表中，以免有人的列表里出现一把自己并没有的“休眠”键盘；在此之前，询问它的间隔会越来越长。如果你的设备在表中却没有出现，请唤醒它并等一分钟；如果仍然没有，请把 `log.txt` 发到 [Issues](https://github.com/qu1ncky/BatteryTray/issues)。
- **键盘**最多每 5 分钟询问一次（有些每 35 分钟一次），因为询问可能让键盘无法进入休眠。
- **Razer BlackShark V3** 每五分钟询问一次：询问更频繁时，耳机会断开 2.4 GHz 连接。因此它的电量可能是几分钟前的。
- **ASUS ROG Omni Receiver**：同一接收器上的鼠标和键盘会分别列出。
- **ASTRO A50** 基座的开关必须拨到 PC，并且在 ASTRO Command Center 打开时无法读取。
- **ATK N9** 耳机在 ATK HUB 打开时无法读取：两者不能同时使用接收器。
- **Sony PULSE 3D** 和 **Incott 鼠标**只在有变化时才报告，所以会在开机或移动后稍晚一点出现。
- **通过经典蓝牙连接的 Xbox 手柄**会在手柄发送电池报告后出现。
- **蓝牙设备**只在连接时列出：断开后 Windows 仍会保留一个过时的百分比。在 Windows 上，低功耗蓝牙设备的电量直接从设备上读取。在 Mac 上，蓝牙设备连接后且 macOS 已知道其电量时才会出现；macOS 自己不显示电量的低功耗蓝牙设备需要蓝牙权限。
- **iPhone 和 iPad**（Mac）只能通过数据线读取，并且要先信任这台 Mac——BatteryTray 从不请求配对，所以如果列表里没有你的设备，请在访达中连接一次并轻点“信任”。
- **在 Mac 上，键盘以及带键盘按键的鼠标**只有在获得“**输入监控**”权限后才能读取（macOS 要求所有打开此类设备的应用都具备该权限）。在你允许之前，这类设备会显示需要“输入监控”权限：点击列表上方提示条中的“允许”，或在“系统设置 → 隐私与安全性 → 输入监控”中打开 BatteryTray。BatteryTray 只读取电量，从不读取你输入的内容。

## 设备不在列表中？

新设备连接后几秒内就会出现，“刷新电量”会立即查找。如果你的设备没有出现，请[提交 issue](https://github.com/qu1ncky/BatteryTray/issues)，附上设备连接时下面这条命令的输出（设备接收器的 USB ID 和名称）以及日志。

**Windows**，在 PowerShell 中：

```powershell
Get-PnpDevice -PresentOnly | ? InstanceId -match '^USB\\VID_\w{4}&PID_\w{4}\\' | % { "{0}  {1}" -f $_.InstanceId.Substring(4,17), (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_BusReportedDeviceDesc).Data }
```

日志位于 `%LOCALAPPDATA%\BatteryTray\log.txt`。诊断轮询也有帮助（把所有设备轮询一次并写入文件）：`"C:\Program Files\BatteryTray\BatteryTray.exe" --dump "%USERPROFILE%\Desktop\battery.txt"`。

**macOS**，在“终端”中：

```sh
ioreg -p IOUSB -l -w0 | awk -F' = ' '/"idVendor"/{v=$2} /"idProduct"/{p=$2} /"USB Product Name"|"kUSBProductString"/{if(n=="")n=$2} /^[ |]*}[ ]*$/{if(v!=""){gsub(/"/,"",n);printf "%04X:%04X  %s\n",v,p,n}; v=p=n=""}'
```

日志位于 `~/Library/Application Support/BatteryTray/log.txt`。诊断轮询也有帮助：`/Applications/BatteryTray.app/Contents/MacOS/BatteryTray --dump ~/Desktop/battery.txt`。

如何添加新设备：[工作原理](how-it-works.md#添加设备)。
