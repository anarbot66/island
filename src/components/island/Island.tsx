import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";

import {
  Battery,
  BatteryCharging,
  Check,
  ChevronLeft,
  ChevronRight,
  Command,
  Copy,
  Cpu,
  ExternalLink,
  HardDrive,
  History,
  Monitor,
  Search,
  Settings,
  Globe,
  X,
  Zap,
} from "lucide-react";

import {
  emptyMetrics,
  type SystemMetrics,
} from "../../types/metrics";

import type { HidDeviceInfo } from "../../types/devices";

import { commands, outputCommands } from "../../commands";

import "./Island.scss";

type InstalledApp = {
  name: string;
  appId: string;
  icon: string | null;
};

type BatteryStatus = {
  deviceName: string;
  batteryPercent: number | null;
  charging: boolean | null;
  rawReport: number[];
  message: string;
};

type CommandOutput = {
  command: string;
  stdout: string;
  stderr: string;
  success: boolean;
  exitCode: number | null;
  durationMs: number;
};

type SearchResult = {
  id: string;
  title: string;
  subtitle: string;
  icon: string | null;
  type: "app" | "command" | "output" | "web";
  action: string;
  keywords?: string[];
  confirmation?: "none" | "required";
};

type IslandMode = "compact" | "expanded" | "hide";
type SearchEngine = "google" | "bing" | "duckduckgo";

type ActivePanel =
  | "none"
  | "history"
  | "settings"
  | "devices"
  | "output";

const SEARCH_ENGINE_STORAGE_KEY = "island:search-engine";

function getInitialSearchEngine(): SearchEngine {
  try {
    const saved = localStorage.getItem(SEARCH_ENGINE_STORAGE_KEY);

    if (
      saved === "google" ||
      saved === "bing" ||
      saved === "duckduckgo"
    ) {
      return saved;
    }
  } catch (error) {
    console.error("Cannot read search engine setting:", error);
  }

  return "google";
}

function getSearchUrl(query: string, engine: SearchEngine): string {
  const encoded = encodeURIComponent(query.trim());

  switch (engine) {
    case "bing":
      return `https://www.bing.com/search?q=${encoded}`;

    case "duckduckgo":
      return `https://duckduckgo.com/?q=${encoded}`;

    default:
      return `https://www.google.com/search?q=${encoded}`;
  }
}

function getSearchEngineName(engine: SearchEngine): string {
  switch (engine) {
    case "bing":
      return "Bing";

    case "duckduckgo":
      return "DuckDuckGo";

    default:
      return "Google";
  }
}

function getUsageColor(value: number): string {
  if (value >= 85) return "#ef6464";
  if (value >= 65) return "#e5ad55";

  return "#a5d6a7";
}

function MetricBar({
  value,
  color,
}: {
  value: number;
  color?: string;
}) {
  const normalized = Math.max(0, Math.min(100, value));

  return (
    <div className="island-metric-bar">
      <div
        className="island-metric-bar__fill"
        style={{
          width: `${normalized}%`,
          background: color ?? getUsageColor(normalized),
        }}
      />
    </div>
  );
}

function getIconSrc(icon: string | null): string | undefined {
  if (!icon) return undefined;

  const value = icon.trim();

  if (!value) return undefined;

  if (value.startsWith("data:image/")) {
    return value.replace(
      /^(data:image\/[^;]+;base64,)(?:data:image\/[^;]+;base64,)+/i,
      "$1",
    );
  }

  return `data:image/png;base64,${value}`;
}

function AppIcon({
  icon,
  fallback,
}: {
  icon: string | null;
  fallback: ReactNode;
}) {
  const src = getIconSrc(icon);

  if (src) {
    return (
      <img
        className="island-result__image"
        src={src}
        alt=""
        draggable={false}
      />
    );
  }

  return (
    <span className="island-result__fallback">
      {fallback}
    </span>
  );
}

export default function Island() {
  const [metrics, setMetrics] = useState<SystemMetrics>(emptyMetrics);

  const [devices, setDevices] = useState<HidDeviceInfo[]>([]);
  const [battery, setBattery] = useState<BatteryStatus | null>(null);

  const [installedApps, setInstalledApps] = useState<InstalledApp[]>([]);
  const [appsLoading, setAppsLoading] = useState(true);
  const [appsError, setAppsError] = useState("");

  const [mode, setMode] = useState<IslandMode>("compact");
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [history, setHistory] = useState<SearchResult[]>([]);

  const [activePanel, setActivePanel] = useState<ActivePanel>("none");

  const [searchEngine, setSearchEngine] = useState<SearchEngine>(
    getInitialSearchEngine,
  );

  const [executionError, setExecutionError] = useState("");

  // Результат выполнения output-команды.
  const [outputResult, setOutputResult] =
    useState<CommandOutput | null>(null);

  const [outputLoading, setOutputLoading] = useState(false);
  const [copyFeedback, setCopyFeedback] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  const resultsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    try {
      localStorage.setItem(SEARCH_ENGINE_STORAGE_KEY, searchEngine);
    } catch (error) {
      console.error("Cannot save search engine setting:", error);
    }
  }, [searchEngine]);

  useEffect(() => {
    let active = true;

    const loadApps = async () => {
      setAppsLoading(true);
      setAppsError("");

      try {
        const apps = await invoke<InstalledApp[]>("get_installed_apps");

        if (active) {
          setInstalledApps(apps);
        }
      } catch (error) {
        console.error("Cannot load installed apps:", error);

        if (active) {
          setAppsError("Не удалось загрузить приложения");
        }
      } finally {
        if (active) {
          setAppsLoading(false);
        }
      }
    };

    void loadApps();

    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;

    const updateMetrics = async () => {
      try {
        const result = await invoke<SystemMetrics>("get_system_metrics");

        if (active) {
          setMetrics(result);
        }
      } catch (error) {
        console.error("Metrics error:", error);
      }
    };

    void updateMetrics();

    const interval = window.setInterval(updateMetrics, 1000);

    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, []);

  useEffect(() => {
    let active = true;

    const updateDevices = async () => {
      try {
        const result = await invoke<HidDeviceInfo[]>(
          "get_connected_devices",
        );

        if (active) {
          setDevices(result);
        }
      } catch (error) {
        console.error("Devices error:", error);
      }
    };

    void updateDevices();

    const interval = window.setInterval(updateDevices, 5000);

    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, []);

  useEffect(() => {
    let active = true;

    const updateBattery = async () => {
      try {
        const result = await invoke<BatteryStatus>("get_rival3_battery");

        if (active) {
          setBattery(result);
        }
      } catch (error) {
        console.error("Battery error:", error);
      }
    };

    void updateBattery();

    const interval = window.setInterval(updateBattery, 10000);

    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const setupListener = async () => {
      unlisten = await listen<IslandMode>("island-mode", (event) => {
        setMode(event.payload);
      });
    };

    void setupListener();

    return () => {
      unlisten?.();
    };
  }, []);

  // Каталог поиска.
  const searchCatalog = useMemo<SearchResult[]>(() => {
    const appResults: SearchResult[] = installedApps.map((app) => ({
      id: `app-${app.appId}`,
      title: app.name,
      subtitle: "Приложение",
      icon: app.icon,
      type: "app",
      action: app.appId,
    }));

    const commandResults: SearchResult[] = commands.map((command) => ({
      id: `command-${command.id}`,
      title: command.title,
      subtitle: command.subtitle,
      icon: null,
      type: "command",
      action: command.action,
      keywords: command.keywords,
      confirmation: command.confirmation,
    }));

    const outputResults: SearchResult[] = outputCommands.map((command) => ({
      id: `output-${command.id}`,
      title: command.title,
      subtitle: command.subtitle,
      icon: null,
      type: "output",
      action: command.action,
      keywords: command.keywords,
    }));

    return [
      ...appResults,
      ...commandResults,
      ...outputResults,
    ];
  }, [installedApps]);

  const results = useMemo(() => {
    const normalizedQuery = query.trim().toLowerCase();

    if (!normalizedQuery) {
      return history.slice(0, 6);
    }

    const localResults = searchCatalog.filter((item) => {
      const searchableText = [
        item.title,
        item.subtitle,
        item.action,
        ...(item.keywords ?? []),
      ]
        .join(" ")
        .toLowerCase();

      return searchableText.includes(normalizedQuery);
    });

    const webResult: SearchResult = {
      id: `web-${normalizedQuery}`,
      title: `Искать «${query.trim()}» в интернете`,
      subtitle: `Открыть поиск через ${getSearchEngineName(searchEngine)}`,
      icon: null,
      type: "web",
      action: getSearchUrl(query, searchEngine),
    };

    return [...localResults.slice(0, 7), webResult];
  }, [query, searchCatalog, history, searchEngine]);

  useEffect(() => {
    setSelectedIndex(0);
    setExecutionError("");
  }, [query, searchEngine]);

  useEffect(() => {
    const container = resultsRef.current;
    const selected = container?.querySelector(
      ".island-result--selected",
    );

    selected?.scrollIntoView({
      block: "nearest",
      behavior: "smooth",
    });
  }, [selectedIndex]);

  useEffect(() => {
    if (mode === "expanded") {
      const timeout = window.setTimeout(() => {
        searchRef.current?.focus();
      }, 80);

      return () => window.clearTimeout(timeout);
    }
  }, [mode]);

  // Выполнение выбранного результата.
  const executeResult = async (result: SearchResult) => {
    setExecutionError("");

    // Команды с текстовым выводом.
    if (result.type === "output") {
      setOutputResult(null);
      setOutputLoading(true);
      setCopyFeedback(false);
      setActivePanel("output");
      setQuery("");

      try {
        const output = await invoke<CommandOutput>(
          "run_output_command",
          {
            command: result.action,
          },
        );

        setOutputResult(output);

        setHistory((previous) => [
          result,
          ...previous.filter((item) => item.id !== result.id),
        ].slice(0, 10));
      } catch (error) {
        console.error("Cannot run output command:", error);

        setExecutionError(
          String(error) || "Не удалось выполнить команду.",
        );
      } finally {
        setOutputLoading(false);
      }

      return;
    }

    try {
      let confirmed = false;

      if (
        result.type === "command" &&
        result.confirmation === "required"
      ) {
        confirmed = window.confirm(
          result.action === "shutdown"
            ? "Вы действительно хотите выключить компьютер?"
            : "Вы действительно хотите перезагрузить компьютер?",
        );

        if (!confirmed) {
          return;
        }
      }

      if (result.type === "app") {
        await invoke("launch_app", {
          appId: result.action,
        });
      } else if (result.type === "web") {
        await openUrl(result.action);
      } else {
        await invoke("execute_command", {
          command: result.action,
          confirmed,
        });
      }

      setHistory((previous) => [
        result,
        ...previous.filter((item) => item.id !== result.id),
      ].slice(0, 10));

      setQuery("");
      setActivePanel("none");
    } catch (error) {
      console.error("Cannot execute search result:", error);

      setExecutionError(
        result.type === "web"
          ? "Не удалось открыть браузер. Проверь подключение opener."
          : String(error) || "Не удалось выполнить действие.",
      );
    }
  };

  // Копирование вывода команды.
  const copyOutput = async () => {
    if (!outputResult) return;

    const text = [
      outputResult.stdout,
      outputResult.stderr,
    ]
      .filter(Boolean)
      .join("\n\n");

    if (!text) return;

    try {
      await navigator.clipboard.writeText(text);

      setCopyFeedback(true);

      window.setTimeout(() => {
        setCopyFeedback(false);
      }, 1200);
    } catch (error) {
      console.error("Cannot copy command output:", error);
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();

      setSelectedIndex((previous) =>
        Math.min(previous + 1, results.length - 1),
      );
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();

      setSelectedIndex((previous) =>
        Math.max(previous - 1, 0),
      );
    }

    if (event.key === "Enter") {
      event.preventDefault();

      const selected = results[selectedIndex];

      if (selected) {
        void executeResult(selected);
      }
    }

    if (event.key === "Escape") {
      event.preventDefault();

      if (activePanel !== "none") {
        setActivePanel("none");
        return;
      }

      setQuery("");
      setExecutionError("");
    }
  };

  const handleSearchFocus = async () => {
    try {
      await invoke("set_search_focus", {
        focus: true,
      });
    } catch (error) {
      console.error("Search focus error:", error);
    }
  };

  const handleSearchBlur = async () => {
    try {
      await invoke("set_search_focus", {
        focus: false,
      });
    } catch (error) {
      console.error("Search blur error:", error);
    }
  };

  const openHistory = () => {
    setActivePanel((current) =>
      current === "history" ? "none" : "history",
    );
    setExecutionError("");
  };

  const openSettings = () => {
    setActivePanel((current) =>
      current === "settings" ? "none" : "settings",
    );
    setExecutionError("");
  };

  const openDevices = () => {
    setActivePanel("devices");
    setExecutionError("");
  };

  const gpuUsage = metrics.gpuUsage ?? 0;
  const batteryLevel = battery?.batteryPercent ?? null;

  return (
    <main
      className={`island-shell ${
        mode === "expanded"
          ? "island-shell--expanded"
          : mode === "hide"
            ? "island-shell--hidden"
            : "island-shell--compact"
      }`}
    >
      <section className="island">
        <header className="island-header">
          <div className="island-brand">
            <div>
              <img src="/Logo.svg" alt="Island" width={25} height={25} />
            </div>

            <span className="island-brand__name">Island</span>
          </div>

          <div className="island-header__metrics">
            <div className="island-header-metric">
              <Cpu size={13} />
              <span>{metrics.cpuUsage.toFixed(0)}%</span>
            </div>

            <div className="island-header-metric">
              <Monitor size={13} />
              <span>{gpuUsage.toFixed(0)}%</span>
            </div>

            <div className="island-header-metric">
              <HardDrive size={13} />
              <span>{metrics.ramUsage.toFixed(0)}%</span>
            </div>
          </div>

          <div className="island-header__actions">
            <button
              type="button"
              className={`island-icon-button ${
                activePanel === "history"
                  ? "island-icon-button--active"
                  : ""
              }`}
              title="История"
              onClick={openHistory}
            >
              <History size={15} />
            </button>

            <button
              type="button"
              className={`island-icon-button ${
                activePanel === "settings" ||
                activePanel === "devices"
                  ? "island-icon-button--active"
                  : ""
              }`}
              title="Настройки Island"
              onClick={openSettings}
            >
              <Settings size={15} />
            </button>
          </div>
        </header>

        <div className="island-search">
          <Search size={17} className="island-search__icon" />

          <input
            ref={searchRef}
            type="text"
            value={query}
            placeholder="Поиск приложений, файлов и команд..."
            onChange={(event) => {
              setQuery(event.target.value);
              setActivePanel("none");
            }}
            onKeyDown={handleKeyDown}
            onFocus={() => void handleSearchFocus()}
            onBlur={() => void handleSearchBlur()}
            spellCheck={false}
          />

          {query && (
            <button
              type="button"
              className="island-search__clear"
              onClick={() => {
                setQuery("");
                setExecutionError("");
                searchRef.current?.focus();
              }}
              title="Очистить"
            >
              <X size={15} />
            </button>
          )}

          <span className="island-search__shortcut">ESC</span>
        </div>

        <div className="island-content">
          {activePanel === "output" ? (
            <div className="island-output">
              <div className="island-output__header">
                <button
                  type="button"
                  className="island-panel-back"
                  onClick={() => setActivePanel("none")}
                >
                  <ChevronLeft size={13} />
                  <span>К результатам</span>
                </button>

                <div className="island-output__actions">
                  {outputResult && (
                    <span
                      className={`island-output__status ${
                        outputResult.success
                          ? "island-output__status--success"
                          : "island-output__status--error"
                      }`}
                    >
                      {outputResult.success ? "Выполнено" : "Ошибка"}
                    </span>
                  )}

                  <button
                    type="button"
                    className="island-icon-button"
                    title="Копировать результат"
                    onClick={() => void copyOutput()}
                    disabled={!outputResult}
                  >
                    {copyFeedback ? (
                      <Check size={14} />
                    ) : (
                      <Copy size={14} />
                    )}
                  </button>
                </div>
              </div>

              {outputLoading ? (
                <div className="island-empty">
                  Выполнение команды...
                </div>
              ) : outputResult ? (
                <div className="island-output__body">
                  <div className="island-output__meta">
                    <span>{outputResult.command}</span>
                    <span>{outputResult.durationMs} мс</span>
                  </div>

                  {outputResult.stdout && (
                    <pre className="island-output__pre">
                      {outputResult.stdout}
                    </pre>
                  )}

                  {outputResult.stderr && (
                    <div className="island-output__stderr">
                      <div className="island-output__label">
                        Дополнительный вывод
                      </div>

                      <pre className="island-output__pre">
                        {outputResult.stderr}
                      </pre>
                    </div>
                  )}

                  {!outputResult.stdout && !outputResult.stderr && (
                    <div className="island-empty">
                      Команда не вернула текстовый результат
                    </div>
                  )}

                  {outputResult.exitCode !== null && (
                    <div className="island-output__exit">
                      Код завершения: {outputResult.exitCode}
                    </div>
                  )}
                </div>
              ) : (
                <div className="island-search-error">
                  {executionError || "Не удалось получить результат"}
                </div>
              )}
            </div>
          ) : activePanel === "history" ? (
            <div className="island-results" ref={resultsRef}>
              <div className="island-section-label">
                Недавние действия
              </div>

              {history.length === 0 ? (
                <div className="island-empty">
                  История пока пуста
                </div>
              ) : (
                history.map((item, index) => (
                  <button
                    key={`${item.id}-${index}`}
                    type="button"
                    className="island-result"
                    style={{
                      animationDelay: `${Math.min(index, 8) * 30}ms`,
                    }}
                    onClick={() => void executeResult(item)}
                  >
                    <AppIcon
                      icon={item.icon}
                      fallback={<History size={16} />}
                    />

                    <span className="island-result__text">
                      <span className="island-result__title">
                        {item.title}
                      </span>

                      <span className="island-result__subtitle">
                        {item.subtitle}
                      </span>
                    </span>

                    <ChevronRight size={15} />
                  </button>
                ))
              )}
            </div>
          ) : activePanel === "settings" ? (
            <div className="island-settings">
              <div className="island-section-label">
                Настройки Island
              </div>

              <div className="island-settings-row">
                <span className="island-settings-row__icon">
                  <Globe size={15} />
                </span>

                <span className="island-settings-row__info">
                  <span className="island-settings-row__title">
                    Поисковая система
                  </span>

                  <span className="island-settings-row__subtitle">
                    Используется для поиска в интернете
                  </span>
                </span>

                <select
                  className="island-settings-select"
                  value={searchEngine}
                  onChange={(event) =>
                    setSearchEngine(event.target.value as SearchEngine)
                  }
                  aria-label="Поисковая система"
                >
                  <option value="google">Google</option>
                  <option value="bing">Bing</option>
                  <option value="duckduckgo">DuckDuckGo</option>
                </select>
              </div>

              <button
                type="button"
                className="island-settings-row island-settings-row--button"
                onClick={openDevices}
              >
                <span className="island-settings-row__icon">
                  <Monitor size={15} />
                </span>

                <span className="island-settings-row__info">
                  <span className="island-settings-row__title">
                    Подключённые устройства
                  </span>

                  <span className="island-settings-row__subtitle">
                    HID-устройства и состояние батареи
                  </span>
                </span>

                <ChevronRight size={15} />
              </button>
            </div>
          ) : activePanel === "devices" ? (
            <div className="island-devices">
              <button
                type="button"
                className="island-panel-back"
                onClick={() => setActivePanel("settings")}
              >
                <ChevronLeft size={13} />
                <span>Настройки Island</span>
              </button>

              <div className="island-devices__list">
                <div className="island-section-label">
                  Подключённые устройства
                </div>

                {devices.length === 0 ? (
                  <div className="island-empty">
                    Устройства не найдены
                  </div>
                ) : (
                  devices.map((device, index) => (
                    <div
                      key={`${device.path}-${index}`}
                      className="island-result island-result--static"
                    >
                      <span className="island-result__fallback">
                        <Monitor size={16} />
                      </span>

                      <span className="island-result__text">
                        <span className="island-result__title">
                          {device.name}
                        </span>

                        <span className="island-result__subtitle">
                          {device.manufacturer || device.deviceType}
                        </span>
                      </span>

                      <Check size={15} className="island-success" />
                    </div>
                  ))
                )}

                {battery && (
                  <div className="island-battery">
                    <div className="island-battery__icon">
                      {battery.charging ? (
                        <BatteryCharging size={17} />
                      ) : (
                        <Battery size={17} />
                      )}
                    </div>

                    <div className="island-battery__info">
                      <span>{battery.deviceName}</span>
                      <span>
                        {batteryLevel !== null
                          ? `${batteryLevel}%`
                          : battery.message}
                      </span>
                    </div>

                    {batteryLevel !== null && (
                      <MetricBar value={batteryLevel} />
                    )}
                  </div>
                )}
              </div>
            </div>
          ) : (
            <div className="island-main-content">
              <div className="island-results" ref={resultsRef}>
                {query.trim() ? (
                  <>
                    <div className="island-section-label">
                      Результаты поиска
                    </div>

                    {results.map((result, index) => (
                      <button
                        key={`${result.id}-${query.trim()}`}
                        type="button"
                        className={`island-result ${
                          selectedIndex === index
                            ? "island-result--selected"
                            : ""
                        }`}
                        style={{
                          animationDelay: `${Math.min(index, 8) * 30}ms`,
                        }}
                        onMouseEnter={() => setSelectedIndex(index)}
                        onClick={() => void executeResult(result)}
                      >
                        <AppIcon
                          icon={result.icon}
                          fallback={
                            result.type === "web" ? (
                              <Globe size={16} />
                            ) : result.type === "command" ||
                              result.type === "output" ? (
                              <Zap size={16} />
                            ) : (
                              <Command size={16} />
                            )
                          }
                        />

                        <span className="island-result__text">
                          <span className="island-result__title">
                            {result.title}
                          </span>

                          <span className="island-result__subtitle">
                            {result.subtitle}
                          </span>
                        </span>

                        {result.type === "web" ? (
                          <ExternalLink size={14} />
                        ) : (
                          <ChevronRight size={15} />
                        )}
                      </button>
                    ))}

                    {results.length === 0 && appsLoading && (
                      <div className="island-empty">
                        Загрузка приложений...
                      </div>
                    )}

                    {results.length === 0 && !appsLoading && (
                      <div className="island-empty">
                        {appsError || "Ничего не найдено"}
                      </div>
                    )}

                    {executionError && (
                      <div className="island-search-error">
                        {executionError}
                      </div>
                    )}
                  </>
                ) : (
                  <></>
                )}
              </div>
            </div>
          )}
        </div>
      </section>
    </main>
  );
}