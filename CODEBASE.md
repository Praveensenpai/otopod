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

### `src/cli/runner.rs` (Role: cli, Lines: 240)
- **Responsibility**: Core cli logic in src/cli/runner.rs
- **Imports**: use crate :: domain :: subtitle :: format_duration , use crate :: infra :: condenser :: { condense_video_with_phase , CondenseOptions , CondenseOutcome } , use crate :: infra :: { config :: Config , ffmpeg , scanner } , use crate :: { tui , ui } , use anyhow :: Result , use inquire :: { Select , Text } , use std :: io :: IsTerminal , use std :: path :: { Path , PathBuf } 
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

### `src/infra/cache.rs` (Role: infra, Lines: 342)
- **Responsibility**: Core infra logic in src/infra/cache.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use sha2 :: { Digest , Sha256 } , use std :: collections :: BTreeMap , use std :: fs :: File , use std :: io :: { Read , Seek , SeekFrom } , use std :: path :: { Path , PathBuf } , use std :: time :: { SystemTime , UNIX_EPOCH } 
- **Types & Enums**:
  ```rust
  pub struct CacheManifest
  pub struct CacheEntry
  pub struct CacheLookup
  ```
- **Public Functions & Signatures**:
  ```rust
  fn cache_path () -> PathBuf
  fn load () -> Self
  fn load_at (path : & Path) -> Self
  fn save (& self) -> Result < () >
  fn save_at (& self , path : & Path) -> Result < () >
  fn is_cached_output_valid (& self , video_path : & Path , output_path : & Path , settings : & str ,) -> bool
  fn find_valid_hit (& self , lookup : & CacheLookup < '_ >) -> Option < & CacheEntry >
  fn record (& mut self , entry : CacheEntry)
  fn cache_key (video_path : & Path) -> String
  fn hash_file_sampled (path : & Path) -> Result < (u64 , String) >
  fn hash_file_full (path : & Path) -> Result < (u64 , String) >
  fn hash_bytes (bytes : & [u8]) -> String
  fn unix_timestamp_now () -> u64
  ```

### `src/infra/condenser.rs` (Role: infra, Lines: 191)
- **Responsibility**: Core infra logic in src/infra/condenser.rs
- **Imports**: use crate :: domain :: subtitle :: { merge_intervals , parse_subtitle_str } , use crate :: infra :: cache :: { hash_bytes , hash_file_full , hash_file_sampled , unix_timestamp_now , CacheEntry , CacheLookup , CacheManifest , } , use crate :: infra :: ffmpeg , use anyhow :: { Context , Result } , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub struct CondenseOptions
  pub struct CondenseOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  fn condense_settings () -> String
  fn expected_output_path (video_path : & Path , output_dir : & Path) -> PathBuf
  fn condense_video_with_phase < F > (video_path : & Path , options : & CondenseOptions < '_ > , mut on_phase : F ,) -> Result < CondenseOutcome > where F : FnMut (& str) ,
  ```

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

### `src/infra/ffmpeg.rs` (Role: infra, Lines: 145)
- **Responsibility**: Core infra logic in src/infra/ffmpeg.rs
- **Imports**: use crate :: domain :: subtitle :: { build_select_filter , SubtitleInterval } , use anyhow :: { Context , Result } , use std :: path :: { Path , PathBuf } , use std :: process :: { Command , Stdio } 
- **Public Functions & Signatures**:
  ```rust
  fn condense_audio (video_path : & Path , intervals : & [SubtitleInterval] , output_path : & Path ,) -> Result < f64 >
  fn find_subtitle (video_path : & Path) -> Option < PathBuf >
  fn probe_embedded_subtitle (video_path : & Path) -> Option < String >
  fn extract_embedded_subtitle (video_path : & Path) -> Option < PathBuf >
  fn get_audio_duration (video_path : & Path) -> Option < f64 >
  ```

### `src/infra/scanner.rs` (Role: infra, Lines: 275)
- **Responsibility**: Core infra logic in src/infra/scanner.rs
- **Imports**: use crate :: domain :: natural :: { is_video_extension , natural_path_cmp } , use anyhow :: Result , use inquire :: { Select , Text } , use std :: cmp :: Ordering , use std :: collections :: HashSet , use std :: path :: { Path , PathBuf } , use walkdir :: WalkDir 
- **Types & Enums**:
  ```rust
  pub struct VideoDiscovery
  ```
- **Public Functions & Signatures**:
  ```rust
  fn is_video_file (path : & Path) -> bool
  fn scan_video_files (base_dir : & Path , max_depth : usize) -> Vec < PathBuf >
  fn format_video_display (path : & Path , videos_dir : & Path , cwd : & Path , cwd_is_home : bool ,) -> String
  fn discover_video_files (videos_dir : & Path , cwd : & Path , home_dir : Option < & Path > ,) -> Vec < PathBuf >
  fn sort_video_files (files : & mut [PathBuf] , cwd : & Path , cwd_is_home : bool)
  fn discover_video_catalog () -> VideoDiscovery
  fn select_video_file (explicit_arg : Option < & str >) -> Result < PathBuf >
  ```

### `src/infra/subtitles.rs` (Role: infra, Lines: 259)
- **Responsibility**: Core infra logic in src/infra/subtitles.rs
- **Imports**: use std :: collections :: { HashMap , HashSet } , use std :: path :: { Path , PathBuf } , use std :: sync :: atomic :: { AtomicBool , Ordering } , use std :: sync :: { mpsc , Arc } 
- **Types & Enums**:
  ```rust
  pub enum SubtitleAvailability
  ```
- **Public Functions & Signatures**:
  ```rust
  fn is_available (& self) -> bool
  fn is_checking (& self) -> bool
  fn badge (& self) -> & 'static str
  fn is_subtitle_extension (ext : & str) -> bool
  fn is_text_subtitle_codec (codec : & str) -> bool
  fn find_external_subtitle (video_path : & Path) -> Option < PathBuf >
  fn detect_initial_availability (videos : & [PathBuf]) -> Vec < SubtitleAvailability >
  fn parse_embedded_probe_output (stdout : & str) -> Option < String >
  fn spawn_subtitle_probe_worker (targets : Vec < (usize , PathBuf) > , cancel : Arc < AtomicBool > ,) -> mpsc :: Receiver < (usize , SubtitleAvailability) >
  ```

### `src/infra.rs` (Role: infra, Lines: 6)
- **Responsibility**: Core infra logic in src/infra.rs

### `src/main.rs` (Role: general, Lines: 11)
- **Responsibility**: Core general logic in src/main.rs
- **Imports**: use anyhow :: Result 

### `src/tui/app.rs` (Role: tui, Lines: 341)
- **Responsibility**: Core tui logic in src/tui/app.rs
- **Imports**: use crate :: infra :: cache :: CacheManifest , use crate :: infra :: condenser :: { condense_settings , expected_output_path , CondenseOutcome } , use crate :: infra :: subtitles :: { detect_initial_availability , SubtitleAvailability } , use crossterm :: event :: { KeyCode , KeyEvent , KeyModifiers } , use ratatui :: widgets :: ListState , use std :: path :: PathBuf 
- **Types & Enums**:
  ```rust
  pub enum AppStep
  pub struct CondenseTarget
  pub enum AppAction
  pub enum CondenseEvent
  pub struct App
  ```
- **Public Functions & Signatures**:
  ```rust
  fn new (videos : Vec < PathBuf > , displays : Vec < String > , output_dir : PathBuf) -> Self
  fn refresh_cached_flags (& mut self)
  fn filter_videos (& mut self)
  fn apply_subtitle_probe (& mut self , index : usize , availability : SubtitleAvailability)
  fn apply_condense_event (& mut self , event : CondenseEvent)
  fn selected_count (& self) -> usize
  fn available_count (& self) -> usize
  fn handle_key (& mut self , key : KeyEvent) -> Option < AppAction >
  ```

### `src/tui/app_tests.rs` (Role: tui, Lines: 78)
- **Responsibility**: Core tui logic in src/tui/app_tests.rs
- **Imports**: use super :: * 

### `src/tui/dialogs.rs` (Role: tui, Lines: 296)
- **Responsibility**: Core tui logic in src/tui/dialogs.rs
- **Imports**: use super :: app :: App , use super :: theme :: { active_block , COLOR_ACCENT , COLOR_ERROR , COLOR_HIGHLIGHT , COLOR_MUTED , COLOR_SUCCESS , COLOR_TEXT , COLOR_WARNING , } , use crate :: domain :: subtitle :: format_duration , use ratatui :: layout :: { Constraint , Direction , Layout , Rect } , use ratatui :: style :: { Modifier , Style } , use ratatui :: text :: { Line , Span } , use ratatui :: widgets :: { Clear , Gauge , Paragraph , Wrap } , use ratatui :: Frame 
- **Public Functions & Signatures**:
  ```rust
  fn render_condensing (frame : & mut Frame < '_ > , area : Rect , app : & App)
  fn render_completed (frame : & mut Frame < '_ > , area : Rect , app : & App)
  fn centered_rect (percent_x : u16 , percent_y : u16 , area : Rect) -> Rect
  ```

### `src/tui/render.rs` (Role: tui, Lines: 190)
- **Responsibility**: Core tui logic in src/tui/render.rs
- **Imports**: use super :: app :: { App , AppStep } , use super :: dialogs :: { render_completed , render_condensing } , use super :: theme :: { default_block , COLOR_ACCENT , COLOR_HIGHLIGHT , COLOR_MUTED , COLOR_SUCCESS , COLOR_TEXT , } , use super :: views :: render_select_videos , use ratatui :: layout :: { Constraint , Direction , Layout , Rect } , use ratatui :: style :: { Modifier , Style } , use ratatui :: text :: { Line , Span } , use ratatui :: widgets :: { Block , Borders , Paragraph } , use ratatui :: Frame 
- **Public Functions & Signatures**:
  ```rust
  fn render (frame : & mut Frame < '_ > , app : & mut App)
  ```

### `src/tui/theme.rs` (Role: tui, Lines: 66)
- **Responsibility**: Core tui logic in src/tui/theme.rs
- **Imports**: use ratatui :: style :: { Color , Modifier , Style } , use ratatui :: widgets :: { Block , BorderType , Borders } 
- **Public Functions & Signatures**:
  ```rust
  fn default_block (title : & str) -> Block < 'static >
  fn active_block (title : & str) -> Block < 'static >
  fn style_selected () -> Style
  fn style_normal () -> Style
  fn style_disabled () -> Style
  fn style_disabled_selected () -> Style
  ```

### `src/tui/views.rs` (Role: tui, Lines: 277)
- **Responsibility**: Core tui logic in src/tui/views.rs
- **Imports**: use super :: app :: App , use super :: theme :: { active_block , default_block , style_disabled , style_disabled_selected , style_normal , style_selected , COLOR_ACCENT , COLOR_ERROR , COLOR_HIGHLIGHT , COLOR_MUTED , COLOR_SUCCESS , COLOR_WARNING , } , use crate :: infra :: subtitles :: SubtitleAvailability , use ratatui :: layout :: { Constraint , Direction , Layout , Rect } , use ratatui :: style :: { Color , Modifier , Style } , use ratatui :: text :: { Line , Span } , use ratatui :: widgets :: { List , ListItem , Paragraph , Wrap } , use ratatui :: Frame 
- **Public Functions & Signatures**:
  ```rust
  fn render_select_videos (frame : & mut Frame < '_ > , area : Rect , app : & mut App)
  ```

### `src/tui.rs` (Role: tui, Lines: 163)
- **Responsibility**: Core tui logic in src/tui.rs
- **Imports**: use crate :: infra :: condenser :: { condense_video_with_phase , CondenseOptions } , use crate :: infra :: scanner :: VideoDiscovery , use crate :: infra :: subtitles :: { spawn_subtitle_probe_worker , SubtitleAvailability } , use anyhow :: Result , use app :: { App , AppAction , CondenseEvent , CondenseTarget } , use crossterm :: event :: { self , Event , KeyEventKind } , use crossterm :: execute , use crossterm :: terminal :: { disable_raw_mode , enable_raw_mode , EnterAlternateScreen , LeaveAlternateScreen , } , use ratatui :: backend :: CrosstermBackend , use ratatui :: Terminal , use std :: io :: stdout , use std :: path :: { Path , PathBuf } , use std :: sync :: atomic :: { AtomicBool , Ordering } , use std :: sync :: { mpsc , Arc } , use std :: time :: Duration 
- **Types & Enums**:
  ```rust
  pub struct TerminalGuard
  ```
- **Public Functions & Signatures**:
  ```rust
  fn new () -> Result < Self >
  fn run_tui (catalog : VideoDiscovery , output_dir : PathBuf , force : bool) -> Result < () >
  ```

### `src/ui.rs` (Role: tui, Lines: 80)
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
  ```

## 4. Execution Lifecycle Trace
1. **Startup**: Entrypoint parses CLI flags & dispatches command.
2. **Execution**: Core domain logic processes inputs and evaluates rules.
3. **Persistence / I/O**: Domain logic calls infra for disk/terminal I/O.
4. **Exit**: Graceful termination with standard exit codes.

## 5. Build, Test & Lint Gates (Not Runtime Verification)
```bash
cargo build --release --target x86_64-unknown-linux-gnu
cargo test --all-targets
cargo clippy --all-targets -- -D warnings && cargo fmt --check
# Gates only; verify changed behavior by running the app/binary/UI.
```
