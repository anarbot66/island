
mod modules;

use modules::system_monitor::{MonitorState, SystemMetrics};
use modules::battery_monitor::{
    get_hid_devices,
    get_rival3_battery as read_rival3_battery,
    BatteryStatus,
    HidDeviceInfo,
};
use modules::icon_provider::get_icon_data;

use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle,
    Emitter,
    Manager,
    PhysicalPosition,
    PhysicalSize,
    State,
    WebviewWindow,
    WindowEvent,
};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
use windows_sys::Win32::{
    Foundation::POINT,
    UI::WindowsAndMessaging::GetCursorPos,
};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledApp {
    name: String,
    app_id: String,
    icon: Option<String>,
    #[serde(skip)]
    icon_path: Option<String>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CommandOutput {
    command: String,
    stdout: String,
    stderr: String,
    success: bool,
    exit_code: Option<i32>,
    duration_ms: u128,
}

static APP_SCAN_RUNNING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn get_system_metrics(
    state: State<'_, Mutex<MonitorState>>,
) -> Result<SystemMetrics, String> {
    let mut monitor = state
        .lock()
        .map_err(|error| error.to_string())?;

    Ok(monitor.collect())
}

#[tauri::command]
fn get_connected_devices() -> Result<Vec<HidDeviceInfo>, String> {
    get_hid_devices()
}

#[tauri::command]
fn get_rival3_battery() -> Result<BatteryStatus, String> {
    read_rival3_battery()
}

#[tauri::command]
fn set_search_focus(
    window: WebviewWindow,
    focus: bool,
) -> Result<(), String> {
    window
        .set_focusable(focus)
        .map_err(|error| error.to_string())?;

    if focus {
        window
            .set_focus()
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}

fn run_powershell(script: &str, error_message: &str) -> Result<(), String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|error| format!("{error_message}: {error}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_string();

        return Err(if error.is_empty() {
            error_message.to_string()
        } else {
            format!("{error_message}: {error}")
        });
    }

    Ok(())
}

fn set_system_volume(level: f32) -> Result<(), String> {
    let script = format!(
        r#"
        $ErrorActionPreference = 'Stop'

        $source = @'
using System;
using System.Runtime.InteropServices;

[ComImport]
[Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
class MMDeviceEnumeratorComObject {{}}

[ComImport]
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator
{{
    int EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
}}

[ComImport]
[Guid("D666063F-1587-4E43-81F1-B948E807363F")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice
{{
    int Activate(
        ref Guid iid,
        int clsCtx,
        IntPtr activationParams,
        out IAudioEndpointVolume volume
    );

    int OpenPropertyStore(int access, out IntPtr properties);
    int GetId(out IntPtr id);
    int GetState(out int state);
}}

[ComImport]
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume
{{
    int RegisterControlChangeNotify(IntPtr notify);
    int UnregisterControlChangeNotify(IntPtr notify);
    int GetChannelCount(out uint count);
    int SetMasterVolumeLevel(float level, ref Guid context);
    int SetMasterVolumeLevelScalar(float level, ref Guid context);
    int GetMasterVolumeLevel(out float level);
    int GetMasterVolumeLevelScalar(out float level);
    int SetChannelVolumeLevel(uint channel, float level, ref Guid context);
    int SetChannelVolumeLevelScalar(uint channel, float level, ref Guid context);
    int GetChannelVolumeLevel(uint channel, out float level);
    int GetChannelVolumeLevelScalar(uint channel, out float level);
    int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid context);
    int GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
}}

public static class AudioControl
{{
    private static IAudioEndpointVolume GetVolume()
    {{
        var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumeratorComObject();

        IMMDevice device;
        Marshal.ThrowExceptionForHR(
            enumerator.GetDefaultAudioEndpoint(0, 1, out device)
        );

        Guid iid = new Guid("5CDF2C82-841E-4546-9722-0CF74078229A");

        IAudioEndpointVolume volume;
        Marshal.ThrowExceptionForHR(
            device.Activate(ref iid, 23, IntPtr.Zero, out volume)
        );

        return volume;
    }}

    public static void SetVolume(float value)
    {{
        var volume = GetVolume();
        Guid context = Guid.Empty;

        Marshal.ThrowExceptionForHR(
            volume.SetMasterVolumeLevelScalar(value, ref context)
        );
    }}

    public static void SetMute(bool muted)
    {{
        var volume = GetVolume();
        Guid context = Guid.Empty;

        Marshal.ThrowExceptionForHR(
            volume.SetMute(muted, ref context)
        );
    }}
}}
'@

        Add-Type -TypeDefinition $source

        [AudioControl]::SetVolume({level})
"#
    );

    run_powershell(&script, "Не удалось изменить громкость")
}

fn set_system_mute(muted: bool) -> Result<(), String> {
    let value = if muted { "$true" } else { "$false" };

    let script = format!(
        r#"
        $ErrorActionPreference = 'Stop'

        $source = @'
using System;
using System.Runtime.InteropServices;

[ComImport]
[Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
class MMDeviceEnumeratorComObject {{}}

[ComImport]
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator
{{
    int EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
}}

[ComImport]
[Guid("D666063F-1587-4E43-81F1-B948E807363F")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice
{{
    int Activate(ref Guid iid, int clsCtx, IntPtr parameters, out IAudioEndpointVolume volume);
    int OpenPropertyStore(int access, out IntPtr properties);
    int GetId(out IntPtr id);
    int GetState(out int state);
}}

[ComImport]
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume
{{
    int RegisterControlChangeNotify(IntPtr notify);
    int UnregisterControlChangeNotify(IntPtr notify);
    int GetChannelCount(out uint count);
    int SetMasterVolumeLevel(float level, ref Guid context);
    int SetMasterVolumeLevelScalar(float level, ref Guid context);
    int GetMasterVolumeLevel(out float level);
    int GetMasterVolumeLevelScalar(out float level);
    int SetChannelVolumeLevel(uint channel, float level, ref Guid context);
    int SetChannelVolumeLevelScalar(uint channel, float level, ref Guid context);
    int GetChannelVolumeLevel(uint channel, out float level);
    int GetChannelVolumeLevelScalar(uint channel, out float level);
    int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid context);
    int GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
}}

public static class AudioControl
{{
    public static void SetMute(bool muted)
    {{
        var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumeratorComObject();

        IMMDevice device;
        Marshal.ThrowExceptionForHR(
            enumerator.GetDefaultAudioEndpoint(0, 1, out device)
        );

        Guid iid = new Guid("5CDF2C82-841E-4546-9722-0CF74078229A");

        IAudioEndpointVolume volume;
        Marshal.ThrowExceptionForHR(
            device.Activate(ref iid, 23, IntPtr.Zero, out volume)
        );

        Guid context = Guid.Empty;

        Marshal.ThrowExceptionForHR(
            volume.SetMute(muted, ref context)
        );
    }}
}}
'@

        Add-Type -TypeDefinition $source
        [AudioControl]::SetMute({value})
"#
    );

    run_powershell(&script, "Не удалось изменить состояние звука")
}

fn switch_to_russian_layout() -> Result<(), String> {
    let script = r#"
        $ErrorActionPreference = 'Stop'

        $source = @'
using System;
using System.Runtime.InteropServices;

public static class KeyboardLayout
{
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr LoadKeyboardLayout(
        string layout,
        uint flags
    );

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool PostMessage(
        IntPtr window,
        uint message,
        IntPtr wParam,
        IntPtr lParam
    );
}
'@

        Add-Type -TypeDefinition $source

        $layout = [KeyboardLayout]::LoadKeyboardLayout('00000419', 1)

        if ($layout -eq [IntPtr]::Zero) {
            throw 'Не удалось загрузить русскую раскладку'
        }

        $window = [KeyboardLayout]::GetForegroundWindow()

        if ($window -eq [IntPtr]::Zero) {
            throw 'Не удалось определить активное окно'
        }

        $result = [KeyboardLayout]::PostMessage(
            $window,
            0x0050,
            [IntPtr]::Zero,
            $layout
        )

        if (-not $result) {
            throw 'Не удалось переключить раскладку'
        }
    "#;

    run_powershell(script, "Не удалось переключить раскладку")
}

// Запуск оснасток Microsoft Management Console (.msc).
fn open_msc(file: &str, error_message: &str) -> Result<(), String> {
    Command::new("mmc.exe")
        .arg(file)
        .spawn()
        .map_err(|error| format!("{error_message}: {error}"))?;

    Ok(())
}

// Запуск элементов панели управления (.cpl).
fn open_cpl(file: &str, error_message: &str) -> Result<(), String> {
    Command::new("control.exe")
        .arg(file)
        .spawn()
        .map_err(|error| format!("{error_message}: {error}"))?;

    Ok(())
}

// Запуск стандартных приложений Windows (.exe).
fn open_exe(file: &str, error_message: &str) -> Result<(), String> {
    Command::new(file)
        .spawn()
        .map_err(|error| format!("{error_message}: {error}"))?;

    Ok(())
}

// Открытие системных URI Windows.
fn open_uri(uri: &str, error_message: &str) -> Result<(), String> {
    Command::new("explorer.exe")
        .arg(uri)
        .spawn()
        .map_err(|error| format!("{error_message}: {error}"))?;

    Ok(())
}

// ======================================================
// OUTPUT COMMANDS
// ======================================================

fn run_output_process(
    title: &str,
    executable: &str,
    args: &[&str],
) -> CommandOutput {
    let started = Instant::now();

    let is_script = executable.ends_with(".cmd")
        || executable.ends_with(".bat");

    let mut process = if is_script {
        // executable и args поступают только из статического whitelist.
        let command_line = if args.is_empty() {
            executable.to_string()
        } else {
            format!("{executable} {}", args.join(" "))
        };

        let mut command = Command::new("cmd.exe");
        command.args(["/D", "/C", &command_line]);
        command
    } else {
        let mut command = Command::new(executable);
        command.args(args);
        command
    };

    process
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    process.creation_flags(0x08000000);

    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(error) => {
            return CommandOutput {
                command: title.to_string(),
                stdout: String::new(),
                stderr: format!(
                    "Не удалось запустить программу. Возможно, она не установлена или отсутствует в PATH.\n{error}"
                ),
                success: false,
                exit_code: None,
                duration_ms: started.elapsed().as_millis(),
            };
        }
    };

    let stdout_reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    });

    let stderr_reader = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    });

    let timeout = Duration::from_secs(15);

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),

            Ok(None) if started.elapsed() < timeout => {
                thread::sleep(Duration::from_millis(40));
            }

            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }

            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout_bytes = stdout_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();

    let stderr_bytes = stderr_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();

    const MAX_OUTPUT: usize = 64 * 1024;

    let stdout = String::from_utf8_lossy(
        &stdout_bytes[..stdout_bytes.len().min(MAX_OUTPUT)]
    )
    .trim()
    .to_string();

    let mut stderr = String::from_utf8_lossy(
        &stderr_bytes[..stderr_bytes.len().min(MAX_OUTPUT)]
    )
    .trim()
    .to_string();

    if status.is_none() {
        if !stderr.is_empty() {
            stderr.push('\n');
        }

        stderr.push_str(
            "Команда превысила лимит времени выполнения (15 секунд)."
        );
    }

    CommandOutput {
        command: title.to_string(),
        stdout,
        stderr,
        success: status
            .map(|value| value.success())
            .unwrap_or(false),
        exit_code: status.and_then(|value| value.code()),
        duration_ms: started.elapsed().as_millis(),
    }
}

#[tauri::command]
fn run_output_command(command: String) -> Result<CommandOutput, String> {
    let (title, executable, args): (&str, &str, &[&str]) =
        match command.as_str() {
            // Python
            "python_version" => ("Python", "python.exe", &["--version"]),
            "py_version" => ("Python Launcher", "py.exe", &["--version"]),
            "pip_version" => ("pip", "pip.exe", &["--version"]),

            // JavaScript / TypeScript
            "node_version" => ("Node.js", "node.exe", &["--version"]),
            "npm_version" => ("npm", "npm.cmd", &["--version"]),
            "npx_version" => ("npx", "npx.cmd", &["--version"]),
            "pnpm_version" => ("pnpm", "pnpm.cmd", &["--version"]),
            "yarn_version" => ("Yarn", "yarn.cmd", &["--version"]),
            "bun_version" => ("Bun", "bun.exe", &["--version"]),
            "deno_version" => ("Deno", "deno.exe", &["--version"]),

            // Rust
            "rustc_version" => ("Rust compiler", "rustc.exe", &["--version"]),
            "cargo_version" => ("Cargo", "cargo.exe", &["--version"]),

            // Go
            "go_version" => ("Go", "go.exe", &["version"]),

            // Java
            "java_version" => ("Java", "java.exe", &["-version"]),
            "javac_version" => ("Java Compiler", "javac.exe", &["-version"]),

            // .NET
            "dotnet_version" => (".NET SDK", "dotnet.exe", &["--version"]),
            "dotnet_sdks" => (".NET SDKs", "dotnet.exe", &["--list-sdks"]),

            // PHP
            "php_version" => ("PHP", "php.exe", &["--version"]),
            "composer_version" => ("Composer", "composer.bat", &["--version"]),

            // Ruby
            "ruby_version" => ("Ruby", "ruby.exe", &["--version"]),
            "gem_version" => ("RubyGems", "gem.cmd", &["--version"]),

            // Инструменты разработки
            "git_version" => ("Git", "git.exe", &["--version"]),
            "docker_version" => ("Docker", "docker.exe", &["--version"]),
            "adb_version" => ("Android Debug Bridge", "adb.exe", &["version"]),
            "flutter_version" => ("Flutter", "flutter.bat", &["--version"]),
            "gradle_version" => ("Gradle", "gradle.bat", &["--version"]),
            "maven_version" => ("Maven", "mvn.cmd", &["--version"]),

            // Информация о Windows
            "hostname" => ("Имя компьютера", "hostname.exe", &[]),
            "whoami" => ("Текущий пользователь", "whoami.exe", &[]),
            "systeminfo" => ("Сведения о системе", "systeminfo.exe", &[]),
            "driverquery" => ("Список драйверов", "driverquery.exe", &[]),

            // Сеть
            "ipconfig" => ("Конфигурация сети", "ipconfig.exe", &[]),
            "ipconfig_all" => (
                "Подробная конфигурация сети",
                "ipconfig.exe",
                &["/all"],
            ),
            "getmac" => ("MAC-адреса", "getmac.exe", &["/v"]),
            "netstat" => ("Сетевые соединения", "netstat.exe", &["-ano"]),
            "arp" => ("ARP-таблица", "arp.exe", &["-a"]),
            "route" => ("Таблица маршрутизации", "route.exe", &["print"]),

            // Питание
            "active_power_plan" => (
                "Активная схема питания",
                "powercfg.exe",
                &["/getactivescheme"],
            ),

            // Поиск расположения инструментов
            "where_python" => ("Расположение Python", "where.exe", &["python"]),
            "where_node" => ("Расположение Node.js", "where.exe", &["node"]),
            "where_git" => ("Расположение Git", "where.exe", &["git"]),
            "where_java" => ("Расположение Java", "where.exe", &["java"]),
            "where_dotnet" => ("Расположение .NET", "where.exe", &["dotnet"]),

            _ => {
                return Err(format!(
                    "Неизвестная output-команда: {command}"
                ));
            }
        };

    Ok(run_output_process(title, executable, args))
}

// ======================================================
// EXISTING SYSTEM COMMANDS
// ======================================================

#[tauri::command]
fn execute_command(
    command: String,
    confirmed: bool,
) -> Result<(), String> {
    match command.as_str() {
        // ==========================================
        // ПИТАНИЕ И СИСТЕМА
        // ==========================================

        "shutdown" => {
            if !confirmed {
                return Err("Для выключения требуется подтверждение".to_string());
            }

            Command::new("shutdown.exe")
                .args(["/s", "/t", "0"])
                .spawn()
                .map_err(|error| {
                    format!("Не удалось выключить компьютер: {error}")
                })?;
        }

        "restart" => {
            if !confirmed {
                return Err("Для перезагрузки требуется подтверждение".to_string());
            }

            Command::new("shutdown.exe")
                .args(["/r", "/t", "0"])
                .spawn()
                .map_err(|error| {
                    format!("Не удалось перезагрузить компьютер: {error}")
                })?;
        }

        "sleep" => {
            Command::new("rundll32.exe")
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .spawn()
                .map_err(|error| {
                    format!("Не удалось перевести компьютер в сон: {error}")
                })?;
        }

        "lock" => {
            Command::new("rundll32.exe")
                .args(["user32.dll,LockWorkStation"])
                .spawn()
                .map_err(|error| {
                    format!("Не удалось заблокировать компьютер: {error}")
                })?;
        }

        // ==========================================
        // СИСТЕМНЫЕ ПРИЛОЖЕНИЯ
        // ==========================================

        "settings" => {
            open_uri(
                "ms-settings:",
                "Не удалось открыть настройки Windows",
            )?;
        }

        "taskmgr" => {
            open_exe(
                "taskmgr.exe",
                "Не удалось открыть диспетчер задач",
            )?;
        }

        "winver" => {
            open_exe(
                "winver.exe",
                "Не удалось открыть сведения о Windows",
            )?;
        }

        "system_info" => {
            open_exe(
                "msinfo32.exe",
                "Не удалось открыть сведения о системе",
            )?;
        }

        "system_configuration" => {
            open_exe(
                "msconfig.exe",
                "Не удалось открыть конфигурацию системы",
            )?;
        }

        // ==========================================
        // ОСНАСТКИ WINDOWS (.MSC)
        // ==========================================

        "device_manager" => {
            open_msc(
                "devmgmt.msc",
                "Не удалось открыть диспетчер устройств",
            )?;
        }

        "disk_management" => {
            open_msc(
                "diskmgmt.msc",
                "Не удалось открыть управление дисками",
            )?;
        }

        "computer_management" => {
            open_msc(
                "compmgmt.msc",
                "Не удалось открыть управление компьютером",
            )?;
        }

        "services" => {
            open_msc(
                "services.msc",
                "Не удалось открыть службы Windows",
            )?;
        }

        "event_viewer" => {
            open_msc(
                "eventvwr.msc",
                "Не удалось открыть просмотр событий",
            )?;
        }

        "task_scheduler" => {
            open_msc(
                "taskschd.msc",
                "Не удалось открыть планировщик заданий",
            )?;
        }

        "performance_monitor" => {
            open_msc(
                "perfmon.msc",
                "Не удалось открыть монитор производительности",
            )?;
        }

        // ==========================================
        // СИСТЕМНЫЕ УТИЛИТЫ
        // ==========================================

        "resource_monitor" => {
            open_exe(
                "resmon.exe",
                "Не удалось открыть монитор ресурсов",
            )?;
        }

        "registry_editor" => {
            open_exe(
                "regedit.exe",
                "Не удалось открыть редактор реестра",
            )?;
        }

        "directx_diagnostic" => {
            open_exe(
                "dxdiag.exe",
                "Не удалось открыть диагностику DirectX",
            )?;
        }

        "memory_diagnostic" => {
            open_exe(
                "mdsched.exe",
                "Не удалось открыть диагностику памяти",
            )?;
        }

        "disk_cleanup" => {
            open_exe(
                "cleanmgr.exe",
                "Не удалось открыть очистку диска",
            )?;
        }

        "optimize_drives" => {
            open_exe(
                "dfrgui.exe",
                "Не удалось открыть оптимизацию дисков",
            )?;
        }

        // ==========================================
        // ПАНЕЛЬ УПРАВЛЕНИЯ (.CPL)
        // ==========================================

        "control_panel" => {
            open_exe(
                "control.exe",
                "Не удалось открыть панель управления",
            )?;
        }

        "programs" | "programs_features" => {
            open_cpl(
                "appwiz.cpl",
                "Не удалось открыть список программ",
            )?;
        }

        "firewall" => {
            open_cpl(
                "firewall.cpl",
                "Не удалось открыть брандмауэр Windows",
            )?;
        }

        "credential_manager" => {
            Command::new("control.exe")
                .args(["/name", "Microsoft.CredentialManager"])
                .spawn()
                .map_err(|error| {
                    format!("Не удалось открыть диспетчер учётных данных: {error}")
                })?;
        }

        // ==========================================
        // СЕТЬ
        // ==========================================

        "network_connections" => {
            open_cpl(
                "ncpa.cpl",
                "Не удалось открыть сетевые подключения",
            )?;
        }

        // ==========================================
        // ПАРАМЕТРЫ WINDOWS
        // ==========================================

        "display_settings" => {
            open_uri(
                "ms-settings:display",
                "Не удалось открыть параметры экрана",
            )?;
        }

        "sound_settings" => {
            open_uri(
                "ms-settings:sound",
                "Не удалось открыть параметры звука",
            )?;
        }

        "startup_apps" => {
            open_uri(
                "ms-settings:startupapps",
                "Не удалось открыть автозагрузку",
            )?;
        }

        "night_light" => {
            open_uri(
                "ms-settings:nightlight",
                "Не удалось открыть настройки ночного света",
            )?;
        }

        "personalization" => {
            open_uri(
                "ms-settings:personalization",
                "Не удалось открыть персонализацию",
            )?;
        }

        "background" => {
            open_uri(
                "ms-settings:personalization-background",
                "Не удалось открыть настройки фона",
            )?;
        }

        "colors" => {
            open_uri(
                "ms-settings:personalization-colors",
                "Не удалось открыть настройки цветов",
            )?;
        }

        "themes" => {
            open_uri(
                "ms-settings:themes",
                "Не удалось открыть темы",
            )?;
        }

        "lock_screen_settings" => {
            open_uri(
                "ms-settings:lockscreen",
                "Не удалось открыть настройки экрана блокировки",
            )?;
        }

        "font_settings" => {
            open_uri(
                "ms-settings:fonts",
                "Не удалось открыть настройки шрифтов",
            )?;
        }

        "taskbar_settings" => {
            open_uri(
                "ms-settings:taskbar",
                "Не удалось открыть настройки панели задач",
            )?;
        }

        "date_time_settings" => {
            open_uri(
                "ms-settings:dateandtime",
                "Не удалось открыть настройки даты и времени",
            )?;
        }

        "language_settings" => {
            open_uri(
                "ms-settings:regionlanguage",
                "Не удалось открыть языковые настройки",
            )?;
        }

        "accessibility_settings" => {
            open_uri(
                "ms-settings:easeofaccess",
                "Не удалось открыть специальные возможности",
            )?;
        }

        // ==========================================
        // ГРОМКОСТЬ
        // ==========================================

        "volume_50" => set_system_volume(0.5)?,
        "volume_30" => set_system_volume(0.3)?,
        "volume_0" => set_system_volume(0.0)?,
        "volume_mute" => set_system_mute(true)?,
        "volume_unmute" => set_system_mute(false)?,

        // ==========================================
        // РАСКЛАДКА
        // ==========================================

        "language_russian" => {
            switch_to_russian_layout()?;
        }

        _ => {
            return Err(format!(
                "Неизвестная системная команда: {command}"
            ));
        }
    }

    Ok(())
}

// Изменяет размер окна и управление событиями мыши.
// В скрытом состоянии всё окно пропускает клики насквозь.
#[cfg(target_os = "windows")]
fn set_island_window_mode(
    window: &WebviewWindow,
    mode: &str,
    width: i32,
    compact_height: i32,
    expanded_height: i32,
) {
    match mode {
        "hide" => {
            let _ = window.set_ignore_cursor_events(true);
        }

        "compact" => {
            let _ = window.set_ignore_cursor_events(false);

            let _ = window.set_size(PhysicalSize::new(
                width as u32,
                compact_height as u32,
            ));
        }

        "expanded" => {
            let _ = window.set_ignore_cursor_events(false);

            let _ = window.set_size(PhysicalSize::new(
                width as u32,
                expanded_height as u32,
            ));
        }

        _ => {}
    }
}

// Возвращает дисковый кэш мгновенно и запускает обновление в фоне.
#[tauri::command]
fn get_installed_apps(app: AppHandle) -> Result<Vec<InstalledApp>, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;

    fs::create_dir_all(&app_data_dir)
        .map_err(|error| error.to_string())?;

    let cache_path = app_data_dir.join("installed_apps.json");

    let cached_apps = fs::read(&cache_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<InstalledApp>>(&bytes).ok())
        .unwrap_or_default();

    let cache_is_fresh = fs::metadata(&cache_path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .map(|age| age < Duration::from_secs(60 * 60))
        .unwrap_or(false);

    if !cache_is_fresh || cached_apps.is_empty() {
        start_installed_apps_scan(app, cache_path);
    }

    Ok(cached_apps)
}

fn start_installed_apps_scan(app: AppHandle, cache_path: PathBuf) {
    if APP_SCAN_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    thread::spawn(move || {
        match get_installed_apps_blocking() {
            Ok(mut apps) => {
                if let Err(error) = save_installed_apps_cache(&cache_path, &apps) {
                    eprintln!("Cannot save installed apps cache: {error}");
                }

                let _ = app.emit("installed-apps-updated", &apps);

                for installed_app in &mut apps {
                    if let Some(icon_path) = installed_app.icon_path.as_deref() {
                        installed_app.icon = get_icon_data(icon_path);
                    }
                }

                if let Err(error) = save_installed_apps_cache(&cache_path, &apps) {
                    eprintln!("Cannot save installed apps icons: {error}");
                }

                let _ = app.emit("installed-apps-updated", &apps);
            }

            Err(error) => {
                let _ = app.emit("installed-apps-error", &error);
                eprintln!("Installed apps scan failed: {error}");
            }
        }

        APP_SCAN_RUNNING.store(false, Ordering::Release);
    });
}

fn save_installed_apps_cache(
    cache_path: &PathBuf,
    apps: &[InstalledApp],
) -> Result<(), String> {
    let json = serde_json::to_vec(apps)
        .map_err(|error| error.to_string())?;

    fs::write(cache_path, json)
        .map_err(|error| error.to_string())
}

fn get_installed_apps_blocking() -> Result<Vec<InstalledApp>, String> {
    let script = r#"
        [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
        $OutputEncoding = New-Object System.Text.UTF8Encoding($false)

        $apps = New-Object System.Collections.Generic.List[object]
        $indexByKey = @{}
        $shell = New-Object -ComObject WScript.Shell

        function Add-App {
            param(
                [string]$Name,
                [string]$AppId,
                [string]$IconPath,
                [string]$TargetPath = ''
            )

            if ([string]::IsNullOrWhiteSpace($Name) -or
                [string]::IsNullOrWhiteSpace($AppId)) {
                return
            }

            $Name = $Name.Trim()
            $AppId = [Environment]::ExpandEnvironmentVariables($AppId.Trim())
            $IconPath = [Environment]::ExpandEnvironmentVariables(
                [string]$IconPath
            ).Trim()

            $TargetPath = [Environment]::ExpandEnvironmentVariables(
                [string]$TargetPath
            ).Trim().Trim('"')

            if ($AppId -match '^https?://') {
                return
            }

            if ($AppId -match '!') {
                $key = 'uwp:' + $AppId.ToLowerInvariant()
            }
            else {
                $identity = $TargetPath

                if (-not $identity) {
                    $identity = $AppId
                }

                try {
                    $identity = [IO.Path]::GetFullPath($identity)
                } catch {}

                $key = 'path:' + $identity.ToLowerInvariant()
            }

            if ($indexByKey.ContainsKey($key)) {
                $existing = $apps[$indexByKey[$key]]

                if (
                    [string]::IsNullOrWhiteSpace($existing.IconPath) -and
                    -not [string]::IsNullOrWhiteSpace($IconPath)
                ) {
                    $existing.IconPath = $IconPath
                }

                return
            }

            $indexByKey[$key] = $apps.Count

            $apps.Add([PSCustomObject]@{
                Name = $Name
                AppId = $AppId
                IconPath = $IconPath
            })
        }

        # 1. Приложения из меню Пуск.
        Get-StartApps | ForEach-Object {
            $name = [string]$_.Name
            $appId = [string]$_.AppID

            if ($appId -match '\.lnk$' -and
                (Test-Path -LiteralPath $appId)) {

                try {
                    $shortcut = $shell.CreateShortcut($appId)

                    $target = [string]$shortcut.TargetPath
                    $iconPath = [string]$shortcut.IconLocation

                    if ($iconPath) {
                        $iconPath = $iconPath -replace ',\s*-?\d+$', ''
                        $iconPath = $iconPath.Trim('"')
                    }

                    if (-not $iconPath) {
                        $iconPath = $target
                    }

                    Add-App `
                        -Name $name `
                        -AppId $appId `
                        -IconPath $iconPath `
                        -TargetPath $target
                }
                catch {
                    Add-App -Name $name -AppId $appId -IconPath ''
                }
            }
            elseif ($appId -match '!') {
                Add-App -Name $name -AppId $appId -IconPath ''
            }
            elseif ($appId -match '\.exe$' -and
                    (Test-Path -LiteralPath $appId)) {

                Add-App `
                    -Name $name `
                    -AppId $appId `
                    -IconPath $appId `
                    -TargetPath $appId
            }
        }

        # 2. Ярлыки пользовательского и общего меню Пуск.
        $startMenuFolders = @(
            [Environment]::GetFolderPath('Programs'),
            [Environment]::GetFolderPath('CommonPrograms')
        )

        foreach ($folder in $startMenuFolders) {
            if (-not $folder -or
                -not (Test-Path -LiteralPath $folder)) {
                continue
            }

            Get-ChildItem `
                -LiteralPath $folder `
                -Filter '*.lnk' `
                -File `
                -Recurse `
                -ErrorAction SilentlyContinue |
                ForEach-Object {
                    try {
                        $shortcut = $shell.CreateShortcut($_.FullName)

                        $target = [string]$shortcut.TargetPath

                        if (-not $target -or
                            -not (Test-Path -LiteralPath $target)) {
                            return
                        }

                        $extension = [IO.Path]::GetExtension($target)

                        if ($extension -notin @('.exe', '.com', '.bat', '.cmd')) {
                            return
                        }

                        $iconPath = [string]$shortcut.IconLocation

                        if ($iconPath) {
                            $iconPath = $iconPath -replace ',\s*-?\d+$', ''
                            $iconPath = $iconPath.Trim('"')
                        }

                        if (-not $iconPath -or
                            -not (Test-Path -LiteralPath $iconPath)) {
                            $iconPath = $target
                        }

                        Add-App `
                            -Name $_.BaseName `
                            -AppId $_.FullName `
                            -IconPath $iconPath `
                            -TargetPath $target
                    }
                    catch {}
                }
        }

        # 3. Программы из реестра.
        $uninstallPaths = @(
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
            'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
            'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
        )

        foreach ($registryPath in $uninstallPaths) {
            $entries = Get-ItemProperty `
                -Path $registryPath `
                -ErrorAction SilentlyContinue

            foreach ($entry in $entries) {
                $displayName = [string]$entry.DisplayName

                if ([string]::IsNullOrWhiteSpace($displayName)) {
                    continue
                }

                $displayIcon = [Environment]::ExpandEnvironmentVariables(
                    [string]$entry.DisplayIcon
                )

                $iconPath = ''

                if ($displayIcon -match '^"([^"]+)"') {
                    $iconPath = $Matches[1]
                }
                elseif ($displayIcon -match '^(.+?\.exe)(?:,\s*-?\d+)?$') {
                    $iconPath = $Matches[1]
                }

                if (-not $iconPath -or
                    -not (Test-Path -LiteralPath $iconPath) -or
                    [IO.Path]::GetExtension($iconPath) -ine '.exe') {
                    continue
                }

                Add-App `
                    -Name $displayName `
                    -AppId $iconPath `
                    -IconPath $iconPath `
                    -TargetPath $iconPath
            }
        }

        # 4. Выводим только уникальные приложения.
        foreach ($app in $apps) {
            [Console]::WriteLine(
                ($app.Name + [char]9 + $app.AppId + [char]9 + $app.IconPath)
            )
        }
    "#;

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|error| {
            format!("Не удалось получить список приложений: {error}")
        })?;

    if !output.status.success() {
        return Err(
            String::from_utf8_lossy(&output.stderr)
                .trim()
                .to_string(),
        );
    }

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut apps: Vec<InstalledApp> = Vec::new();
    let mut indexes: HashMap<String, usize> = HashMap::new();

    for line in stdout.lines() {
        let line = line.trim_end_matches('\r');
        let mut parts = line.splitn(3, '\t');

        let Some(name) = parts.next() else {
            continue;
        };

        let Some(app_id) = parts.next() else {
            continue;
        };

        let icon_path = parts.next().unwrap_or("");

        let name = name.trim();
        let app_id = app_id.trim();
        let icon_path = icon_path.trim();

        if name.is_empty() || app_id.is_empty() {
            continue;
        }

        let app = InstalledApp {
            name: name.to_string(),
            app_id: app_id.to_string(),
            icon: None,
            icon_path: if icon_path.is_empty() {
                None
            } else {
                Some(icon_path.to_string())
            },
        };

        let key = if app_id.contains('!') {
            format!("uwp:{}", app_id.to_lowercase())
        } else {
            let path = std::path::Path::new(app_id)
                .canonicalize()
                .unwrap_or_else(|_| std::path::PathBuf::from(app_id));

            format!("path:{}", path.to_string_lossy().to_lowercase())
        };

        if let Some(&index) = indexes.get(&key) {
            if apps[index].icon_path.is_none() && app.icon_path.is_some() {
                apps[index].icon_path = app.icon_path;
            }

            continue;
        }

        indexes.insert(key, apps.len());
        apps.push(app);
    }

    Ok(apps)
}

// Запуск приложения Windows: EXE, ярлык или UWP.
#[tauri::command]
fn launch_app(app_id: String) -> Result<(), String> {
    let app_id = app_id.trim();

    if app_id.is_empty() {
        return Err("Пустой идентификатор приложения".to_string());
    }

    let path = std::path::Path::new(app_id);

    if app_id.to_ascii_lowercase().ends_with(".lnk") {
        if !path.exists() {
            return Err(format!("Ярлык не найден: {app_id}"));
        }

        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map_err(|error| {
                format!("Не удалось открыть ярлык: {error}")
            })?;

        return Ok(());
    }

    if app_id.to_ascii_lowercase().ends_with(".exe") {
        if !path.exists() {
            return Err(format!("Исполняемый файл не найден: {app_id}"));
        }

        Command::new(path)
            .spawn()
            .map_err(|error| {
                format!("Не удалось запустить приложение: {error}")
            })?;

        return Ok(());
    }

    let valid_app_id = app_id
        .chars()
        .all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '.' | '_' | '-' | '!')
        });

    if !valid_app_id {
        return Err("Некорректный идентификатор приложения".to_string());
    }

    Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{app_id}"))
        .spawn()
        .map_err(|error| {
            format!("Не удалось запустить приложение: {error}")
        })?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn start_cursor_monitor(
    window: WebviewWindow,
    monitor_x: i32,
    monitor_y: i32,
    monitor_width: i32,
    scale: f64,
) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(500));

        #[derive(Clone, Copy, PartialEq)]
        enum IslandState {
            Hidden,
            Compact,
            Expanded,
            GracePeriod,
            CollapsingToHidden,
        }

        let mut state = IslandState::Hidden;
        let mut deadline = Instant::now();

        let width = (650.0 * scale) as i32;
        let compact_height = (66.0 * scale) as i32;
        let expanded_height = (330.0 * scale) as i32;

        let island_x = monitor_x + (monitor_width - width) / 2;
        let island_y = monitor_y + (12.0 * scale) as i32;

        let handle_width = (100.0 * scale) as i32;
        let handle_left = monitor_x + (monitor_width - handle_width) / 2;
        let handle_right = handle_left + handle_width;
        let handle_bottom = monitor_y + (12.0 * scale) as i32;

        let mut was_in_activation_zone = false;

        let _ = window.set_ignore_cursor_events(true);

        loop {
            thread::sleep(Duration::from_millis(25));

            let mut cursor = POINT { x: 0, y: 0 };

            let cursor_available = unsafe {
                GetCursorPos(&mut cursor) != 0
            };

            if !cursor_available {
                continue;
            }

            let x = cursor.x;
            let y = cursor.y;
            let now = Instant::now();

            let in_activation_zone =
                x >= handle_left
                    && x <= handle_right
                    && y >= monitor_y
                    && y <= handle_bottom;

            let activation_entered =
                in_activation_zone && !was_in_activation_zone;

            was_in_activation_zone = in_activation_zone;

            let in_compact =
                x >= island_x
                    && x <= island_x + width
                    && y >= island_y
                    && y <= island_y + compact_height;

            let in_expanded =
                x >= island_x
                    && x <= island_x + width
                    && y >= island_y
                    && y <= island_y + expanded_height;

            match state {
                IslandState::Hidden => {
                    if activation_entered {
                        set_island_window_mode(
                            &window,
                            "compact",
                            width,
                            compact_height,
                            expanded_height,
                        );

                        let _ = window.emit("island-mode", "compact");

                        deadline = now + Duration::from_millis(250);
                        state = IslandState::Compact;
                    }
                }

                IslandState::Compact => {
                    if in_compact {
                        set_island_window_mode(
                            &window,
                            "expanded",
                            width,
                            compact_height,
                            expanded_height,
                        );

                        let _ = window.emit("island-mode", "expanded");
                        state = IslandState::Expanded;
                    } else if now >= deadline {
                        deadline = now + Duration::from_secs(10);
                        state = IslandState::CollapsingToHidden;
                    }
                }

                IslandState::Expanded => {
                    if !in_expanded {
                        deadline = now + Duration::from_secs(10);
                        state = IslandState::GracePeriod;
                    }
                }

                IslandState::GracePeriod => {
                    if in_expanded {
                        state = IslandState::Expanded;
                    } else if now >= deadline {
                        let _ = window.emit("island-mode", "compact");

                        deadline = now + Duration::from_millis(350);
                        state = IslandState::CollapsingToHidden;
                    }
                }

                IslandState::CollapsingToHidden => {
                    if activation_entered {
                        set_island_window_mode(
                            &window,
                            "compact",
                            width,
                            compact_height,
                            expanded_height,
                        );

                        let _ = window.emit("island-mode", "compact");

                        deadline = now + Duration::from_millis(250);
                        state = IslandState::Compact;
                    } else if in_compact || in_expanded {
                        set_island_window_mode(
                            &window,
                            "expanded",
                            width,
                            compact_height,
                            expanded_height,
                        );

                        let _ = window.emit("island-mode", "expanded");
                        state = IslandState::Expanded;
                    } else if now >= deadline {
                        let _ = window.emit("island-mode", "hide");

                        set_island_window_mode(
                            &window,
                            "hide",
                            width,
                            compact_height,
                            expanded_height,
                        );

                        state = IslandState::Hidden;
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(Mutex::new(MonitorState::new()))
        .invoke_handler(tauri::generate_handler![
            get_system_metrics,
            get_connected_devices,
            get_rival3_battery,
            set_search_focus,
            get_installed_apps,
            launch_app,
            execute_command,
            run_output_command
        ])
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .expect("Main window not found");

            window.set_focusable(false)?;

            window.set_ignore_cursor_events(true)?;

            #[cfg(target_os = "windows")]
            if let Some(monitor) = window.current_monitor()? {
                let scale = monitor.scale_factor();
                let monitor_size = monitor.size();
                let monitor_position = monitor.position();

                let width = (650.0 * scale) as i32;
                let compact_height = (66.0 * scale) as i32;
                let expanded_height = (330.0 * scale) as i32;

                let x = monitor_position.x
                    + (monitor_size.width as i32 - width) / 2;

                let y = monitor_position.y + (12.0 * scale) as i32;

                window.set_position(PhysicalPosition::new(x, y))?;

                window.set_size(PhysicalSize::new(
                    width as u32,
                    compact_height as u32,
                ))?;

                start_cursor_monitor(
                    window.clone(),
                    monitor_position.x,
                    monitor_position.y,
                    monitor_size.width as i32,
                    scale,
                );

                let _ = expanded_height;
            }

            let close_window = window.clone();

            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = close_window.hide();
                }
            });

            // Меню системного трея.
            let show_item = MenuItem::with_id(
                app,
                "toggle",
                "Показать Island",
                true,
                None::<&str>,
            )?;

            let quit_item = MenuItem::with_id(
                app,
                "quit",
                "Выход",
                true,
                None::<&str>,
            )?;

            let menu = Menu::with_items(
                app,
                &[&show_item, &quit_item],
            )?;

            let icon = app
                .default_window_icon()
                .expect("Default app icon not found")
                .clone();

            let _tray = TrayIconBuilder::new()
                .icon(icon)
                .tooltip("Island")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();

                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.set_ignore_cursor_events(false);

                            if let Some(monitor) = window.current_monitor().ok().flatten() {
                                let scale = monitor.scale_factor();

                                let _ = window.set_size(PhysicalSize::new(
                                    (650.0 * scale) as u32,
                                    (66.0 * scale) as u32,
                                ));
                            }

                            let _ = window.show();
                            let _ = window.emit("island-mode", "compact");
                        }
                    }
                })
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "toggle" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.set_ignore_cursor_events(false);

                                if let Some(monitor) =
                                    window.current_monitor().ok().flatten()
                                {
                                    let scale = monitor.scale_factor();

                                    let _ = window.set_size(PhysicalSize::new(
                                        (650.0 * scale) as u32,
                                        (66.0 * scale) as u32,
                                    ));
                                }

                                let _ = window.show();
                                let _ = window.emit("island-mode", "compact");
                            }
                        }

                        "quit" => {
                            app.exit(0);
                        }

                        _ => {}
                    }
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Error while running Island");
}
