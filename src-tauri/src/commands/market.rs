//! Market data commands. Ticker lookups and price refreshes run in a background thread (they
//! wait their turn in the API queue) and report each step as an event: `identify` / `prices`.
//! `api_status` is the API tab: the budget, queue, caches and log, plus which job runs.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use invest_application::AppError;
use invest_application::market_data::{ApiBudgetDto, ApiStatusDto, Control, HistoryPlanDto, HistoryStep, IdentifyPlanDto, IdentifyStep, RefreshPlanDto, RefreshStep, RunStep};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::{CmdResult, msg};
use crate::state::AppState;

/// A background job and what it is doing.
struct Job {
    id: &'static str,
    label: &'static str,
    /// Bumped by each start and stop; a running thread whose number is no longer current ends.
    counter: AtomicU64,
    /// The number of the thread still running, or 0.
    running: AtomicU64,
    /// While it waits its turn in the queue: until when (ms since the epoch), or 0.
    wait_until: AtomicU64,
}

impl Job {
    const fn new(id: &'static str, label: &'static str) -> Self {
        Self { id, label, counter: AtomicU64::new(0), running: AtomicU64::new(0), wait_until: AtomicU64::new(0) }
    }
}

static IDENTIFY: Job = Job::new("identify", "Ticker lookup");
static PRICES: Job = Job::new("prices", "Price refresh");
static HISTORY: Job = Job::new("history", "Price history");
static JOBS: [&Job; 3] = [&IDENTIFY, &PRICES, &HISTORY];

/// Clears the job's state when its thread ends, however it ends.
struct Running(&'static Job, u64);
impl Drop for Running {
    fn drop(&mut self) {
        if self.0.running.compare_exchange(self.1, 0, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            self.0.wait_until.store(0, Ordering::SeqCst);
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Serialize, Clone)]
struct StepEvent<S> {
    step: S,
    /// Still running after this step?
    running: bool,
}

/// Runs `step` until the job ends or is stopped, sending each step to the UI. Waits (queue,
/// per-minute limit) are slept here, in short slices so a stop is quick.
fn run<S>(app: AppHandle, job: &'static Job, stopped: fn(String) -> S, step: fn(&AppState, &[String]) -> Result<S, AppError>) -> CmdResult<()>
where
    S: RunStep + Serialize + Clone + Send + 'static,
{
    let event = job.id;
    let counter = &job.counter;
    let me = counter.fetch_add(1, Ordering::SeqCst) + 1;
    job.running.store(me, Ordering::SeqCst);
    job.wait_until.store(0, Ordering::SeqCst);
    std::thread::Builder::new()
        .name(event.into())
        .spawn(move || {
            let _running = Running(job, me);
            let current = || counter.load(Ordering::SeqCst) == me;
            let send = |step: S, running: bool| {
                let _ = app.emit_to("main", event, StepEvent { step, running });
            };
            let mut skip: Vec<String> = Vec::new();
            while current() {
                let s = match step(&app.state::<AppState>(), &skip) {
                    Ok(s) => s,
                    Err(e) => return send(stopped(e.to_string()), false),
                };
                match s.control() {
                    Control::End => return send(s, false),
                    Control::Skip(item) => skip.push(item),
                    Control::Next => {}
                    Control::Wait(d) => {
                        // the short gaps between calls aren't worth a line in the UI
                        if d >= Duration::from_secs(3) {
                            send(s, true);
                        }
                        if current() {
                            job.wait_until.store(now_ms() + d.as_millis() as u64, Ordering::SeqCst);
                        }
                        let until = Instant::now() + d;
                        while current() && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(100).min(until.saturating_duration_since(Instant::now())));
                        }
                        if current() {
                            job.wait_until.store(0, Ordering::SeqCst);
                        }
                        continue;
                    }
                }
                send(s, true);
            }
        })
        .map(|_| ())
        .map_err(|e| {
            job.running.store(0, Ordering::SeqCst);
            e.to_string()
        })
}

#[derive(Serialize)]
pub struct JobDto {
    id: &'static str,
    label: &'static str,
    running: bool,
    /// Waiting its turn in the queue until then (ms since the epoch).
    wait_until: Option<u64>,
}

#[derive(Serialize)]
pub struct ApiTabDto {
    #[serde(flatten)]
    status: ApiStatusDto,
    jobs: Vec<JobDto>,
}

#[tauri::command]
pub async fn api_status(state: State<'_, AppState>) -> CmdResult<ApiTabDto> {
    let status = state.get_api_status.execute().map_err(msg)?;
    let jobs = JOBS
        .iter()
        .map(|j| JobDto {
            id: j.id,
            label: j.label,
            running: j.running.load(Ordering::SeqCst) != 0,
            wait_until: Some(j.wait_until.load(Ordering::SeqCst)).filter(|t| *t != 0),
        })
        .collect();
    Ok(ApiTabDto { status, jobs })
}

#[tauri::command]
pub async fn api_budget(state: State<'_, AppState>) -> CmdResult<ApiBudgetDto> {
    state.get_api_budget.execute().map_err(msg)
}

#[tauri::command]
pub async fn identify_plan(state: State<'_, AppState>) -> CmdResult<IdentifyPlanDto> {
    state.identify_tickers.plan().map_err(msg)
}

#[tauri::command]
pub fn identify_start(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().identify_tickers.begin().map_err(msg)?;
    run(app, &IDENTIFY, |reason| IdentifyStep::Stopped { reason }, |s, skip| s.identify_tickers.step(skip))
}

#[tauri::command]
pub fn identify_stop(app: AppHandle) {
    IDENTIFY.counter.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit_to("main", "identify", StepEvent { step: IdentifyStep::Stopped { reason: "stopped".into() }, running: false });
}

#[tauri::command]
pub async fn prices_plan(state: State<'_, AppState>) -> CmdResult<RefreshPlanDto> {
    state.refresh_prices.plan().map_err(msg)
}

#[tauri::command]
pub fn prices_start(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().refresh_prices.begin().map_err(msg)?;
    run(app, &PRICES, |reason| RefreshStep::Stopped { reason }, |s, skip| s.refresh_prices.step(skip))
}

#[tauri::command]
pub fn prices_stop(app: AppHandle) {
    PRICES.counter.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit_to("main", "prices", StepEvent { step: RefreshStep::Stopped { reason: "stopped".into() }, running: false });
}

fn interval(id: &str) -> CmdResult<invest_core::ports::Interval> {
    invest_core::ports::Interval::from_id(id).ok_or_else(|| format!("unknown interval \"{id}\""))
}

#[tauri::command]
pub async fn history_plan(state: State<'_, AppState>, tickers: Vec<String>, interval_id: String) -> CmdResult<HistoryPlanDto> {
    state.fetch_history.plan(&tickers, interval(&interval_id)?).map_err(msg)
}

/// Fetches the histories in the background; each step comes as a `history` event.
#[tauri::command]
pub fn history_start(app: AppHandle, tickers: Vec<String>, interval_id: String) -> CmdResult<()> {
    app.state::<AppState>().fetch_history.want(&tickers, interval(&interval_id)?).map_err(msg)?;
    run(app, &HISTORY, |reason| HistoryStep::Stopped { reason }, |s, skip| s.fetch_history.step(skip))
}

#[tauri::command]
pub fn history_stop(app: AppHandle) {
    HISTORY.counter.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit_to("main", "history", StepEvent { step: HistoryStep::Stopped { reason: "stopped".into() }, running: false });
}

/// Is a price refresh I started running (the scheduler then leaves prices to it)?
pub fn prices_running() -> bool {
    PRICES.running.load(Ordering::SeqCst) != 0
}
