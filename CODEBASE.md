# CODEBASE.md: otopod Semantic Digest

> **Notice**: AI-optimized semantic index. Do not write narrative prose. Keep token density high.

## 1. System Topology & Data Flow
```text
Entrypoint ──> CLI/Parser ──> Domain Logic ──> Infra/IO
```

## 2. Global Constraints & Architecture Patterns
- **Primary Language**: Rust 2021 edition
- **Architectural Paradigm**: Role-based (domain/, infra/, api/cli/, tui/)
- **Hard Constraints**: <400 lines/file, <60 lines/fn, zero production unwrap(), 0 warnings.
- **Target Distribution**: Linux x86_64 standalone binary

## 3. Module & Interface Skeleton

### `src/cli/runner.rs` (Role: cli, Lines: 193)
- **Responsibility**: Core cli logic in src/cli/runner.rs
- **Imports**: use crate :: domain :: subtitle :: { format_duration , merge_intervals } , use crate :: infra :: { config :: Config , ffmpeg , scanner } , use crate :: ui , use anyhow :: Result , use inquire :: { Select , Text } , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum CliAction
  ```
- **Public Functions & Signatures**:
  ```rust
  fn parse_args (args : & [String]) -> CliAction
  fn run () -> Result < () >
  ```

### `src/cli.rs` (Role: cli, Lines: 1)
- **Responsibility**: Core cli logic in src/cli.rs

### `src/domain/natural.rs` (Role: domain, Lines: 102)
- **Responsibility**: Core domain logic in src/domain/natural.rs
- **Imports**: use std :: cmp :: Ordering , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn is_video_extension (ext : & str) -> bool
  fn natural_path_cmp (left : & Path , right : & Path) -> Ordering
  fn natural_cmp (left : & str , right : & str) -> Ordering
  ```

### `src/domain/subtitle.rs` (Role: domain, Lines: 176)
- **Responsibility**: Core domain logic in src/domain/subtitle.rs
- **Imports**: use anyhow :: Result , use regex :: Regex , use std :: cmp :: Ordering 
- **Types & Enums**:
  ```rust
  pub struct SubtitleInterval
  ```
- **Public Functions & Signatures**:
  ```rust
  fn parse_subtitle_str (content : & str) -> Result < Vec < SubtitleInterval > >
  fn merge_intervals (intervals : & [SubtitleInterval] , padding : f64) -> Vec < SubtitleInterval >
  fn build_select_filter (intervals : & [SubtitleInterval]) -> String
  fn format_duration (secs : f64) -> String
  ```

### `src/domain.rs` (Role: domain, Lines: 2)
- **Responsibility**: Core domain logic in src/domain.rs

### `src/infra/config.rs` (Role: infra, Lines: 74)
- **Responsibility**: Core infra logic in src/infra/config.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: path :: PathBuf 
- **Types & Enums**:
  ```rust
  pub struct Config
  ```
- **Public Functions & Signatures**:
  ```rust
  fn config_path () -> PathBuf
  fn load () -> Result < Self >
  fn save (& self) -> Result < () >
  fn resolved_output_dir (& self) -> PathBuf
  ```

### `src/infra/ffmpeg.rs` (Role: infra, Lines: 133)
- **Responsibility**: Core infra logic in src/infra/ffmpeg.rs
- **Imports**: use crate :: domain :: subtitle :: { build_select_filter , parse_subtitle_str , SubtitleInterval } , use anyhow :: { Context , Result } , use std :: path :: { Path , PathBuf } , use std :: process :: { Command , Stdio } 
- **Public Functions & Signatures**:
  ```rust
  fn parse_subtitle (sub_path : & Path) -> Result < Vec < SubtitleInterval > >
  fn condense_audio (video_path : & Path , intervals : & [SubtitleInterval] , output_path : & Path ,) -> Result < f64 >
  fn find_subtitle (video_path : & Path) -> Option < PathBuf >
  fn extract_embedded_subtitle (video_path : & Path) -> Option < PathBuf >
  fn get_audio_duration (video_path : & Path) -> Option < f64 >
  ```

### `src/infra/scanner.rs` (Role: infra, Lines: 253)
- **Responsibility**: Core infra logic in src/infra/scanner.rs
- **Imports**: use crate :: domain :: natural :: { is_video_extension , natural_path_cmp } , use anyhow :: Result , use inquire :: { Select , Text } , use std :: cmp :: Ordering , use std :: collections :: HashSet , use std :: path :: { Path , PathBuf } , use walkdir :: WalkDir 
- **Public Functions & Signatures**:
  ```rust
  fn is_video_file (path : & Path) -> bool
  fn scan_video_files (base_dir : & Path , max_depth : usize) -> Vec < PathBuf >
  fn format_video_display (path : & Path , videos_dir : & Path , cwd : & Path , cwd_is_home : bool ,) -> String
  fn discover_video_files (videos_dir : & Path , cwd : & Path , home_dir : Option < & Path > ,) -> Vec < PathBuf >
  fn sort_video_files (files : & mut [PathBuf] , cwd : & Path , cwd_is_home : bool)
  fn select_video_file (explicit_arg : Option < & str >) -> Result < PathBuf >
  ```

### `src/infra.rs` (Role: infra, Lines: 3)
- **Responsibility**: Core infra logic in src/infra.rs

### `src/main.rs` (Role: general, Lines: 10)
- **Responsibility**: Core general logic in src/main.rs
- **Imports**: use anyhow :: Result 

### `src/ui.rs` (Role: tui, Lines: 84)
- **Responsibility**: Core tui logic in src/ui.rs
- **Imports**: use console :: style , use indicatif :: { ProgressBar , ProgressStyle } , use inquire :: ui :: { Attributes , Color , RenderConfig , StyleSheet , Styled } , use std :: borrow :: Cow , use std :: time :: Duration 
- **Public Functions & Signatures**:
  ```rust
  fn print_banner ()
  fn custom_render_config () -> RenderConfig < 'static >
  fn create_spinner (msg : impl Into < Cow < 'static , str > >) -> ProgressBar
  fn print_step (step : usize , total : usize , title : & str)
  fn print_success (msg : & str)
  fn print_info (msg : & str)
  fn print_warning (msg : & str)
  fn print_error (msg : & str)
  ```

## 4. Execution Lifecycle Trace
1. **Startup**: Entrypoint parses CLI flags & dispatches command.
2. **Execution**: Core domain logic processes inputs and evaluates rules.
3. **Persistence / I/O**: Domain logic calls infra for disk/terminal I/O.
4. **Exit**: Graceful termination with standard exit codes.

## 5. Verification Commands
```bash
cargo build --release --target x86_64-unknown-linux-gnu
cargo test --all-targets
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```
