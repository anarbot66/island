# Island

<p align="center">
  <img src="public/Logo.svg" width="120" alt="Island logo">
</p>

<p align="center">
  Минималистичный центр быстрого доступа к системным функциям и инструментам Windows.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows-555555?style=flat-square">
  <img src="https://img.shields.io/badge/Tauri-2-555555?style=flat-square">
  <img src="https://img.shields.io/badge/Rust-2024-555555?style=flat-square">
  <img src="https://img.shields.io/badge/React-19-555555?style=flat-square">
  <img src="https://img.shields.io/badge/TypeScript-6-555555?style=flat-square">
  <img src="https://img.shields.io/badge/version-0.1.0-555555?style=flat-square">
</p>

---

## О проекте

**Island** — компактное desktop-приложение, созданное для более удобного взаимодействия с Windows.

Оно объединяет системные команды, инструменты операционной системы и повседневные функции в одном минималистичном интерфейсе.

Вместо поиска нужных возможностей в разных разделах Windows, Island предлагает единое пространство для быстрого доступа к ним.

Проект строится вокруг простой идеи: операционная система должна быть удобной не только в использовании, но и во взаимодействии с ней.

## Возможности

- **Системные команды** — быстрый доступ к основным операциям Windows.
- **Системные инструменты** — запуск встроенных приложений и утилит.
- **Управление системой** — взаимодействие с отдельными функциями Windows.
- **Каталог команд** — структурированная система действий с категориями и ключевыми словами.
- **Компактный интерфейс** — минималистичная оболочка, ориентированная на быстрый доступ.

*Проект находится на ранней стадии разработки. Список функций будет расширяться.*

## Технологический стек

| Технология | Использование |
|---|---|
| Tauri 2 | Desktop-оболочка |
| Rust | Нативная логика |
| React 19 | Пользовательский интерфейс |
| TypeScript 6 | Типизация и логика приложения |
| Vite 8 | Сборка и разработка |
| SCSS | Стилизация |
| Lucide React | Иконки |
| Windows API | Интеграция с Windows |

## Архитектура

Island использует гибридную архитектуру:

- **Frontend:** React и TypeScript отвечают за интерфейс и взаимодействие с пользователем.
- **Backend:** Rust выполняет нативные операции и обеспечивает системную интеграцию.
- **Runtime:** Tauri связывает обе части в полноценное desktop-приложение.

## Запуск проекта

### Требования

- Windows 10 / 11
- Node.js и npm
- Rust и Cargo
- Microsoft C++ Build Tools
- Microsoft Edge WebView2 Runtime

### Установка

```bash
git clone https://github.com/anarbot66/island.git
cd island
npm install
```

### Разработка

```bash
npx tauri dev
```

### Сборка

```bash
npm run build
npx tauri build
```

### Создание установщика Windows

```bash
npx tauri build --bundles nsis
```

Готовый установщик появится в:

```text
src-tauri/target/release/bundle/nsis/
```

## Планы развития

- [ ] Расширение каталога команд.
- [ ] Развитие системных инструментов.
- [ ] Улучшение поиска и навигации.
- [ ] Дальнейшая оптимизация и развитие приложения.
- [ ] Кастомизация Island
