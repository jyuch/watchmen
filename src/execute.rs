use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::fs::{remove_file, File};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::{sleep, sleep_until};
use tokio::{io, join};

use crate::config::Config;
use crate::schedule::calculate_deadline;

pub struct ExecuteResult {
    pub pid: u32,
    pub start_date: String,
    pub exit_status: ExitStatus,
}

impl ExecuteResult {
    pub fn code(&self) -> i32 {
        self.exit_status.code().unwrap_or(0)
    }
}

pub async fn execute(config: &Config) -> anyhow::Result<ExecuteResult> {
    let start_datetime = chrono::Local::now();
    let start_date = start_datetime.format("%Y%m%dT%H%M%S%z").to_string();

    let deadline = if let Some(execute_until) = &config.execute.until {
        let deadline = calculate_deadline(execute_until, start_datetime)?;
        tracing::debug!("deadline is {:?}", deadline);
        Some(deadline)
    } else {
        None
    };

    let mut cmd = Command::new(&config.execute.executable);

    if let Some(param) = &config.execute.param {
        cmd.args(param);
    }

    if let Some(current_dir) = &config.execute.current_dir {
        cmd.current_dir(current_dir);
    }

    if let Some(env) = &config.execute.env {
        for it in env {
            cmd.env(&it.key, &it.value);
        }
    }

    if config.log.is_some() {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }

    let p = cmd.spawn()?;
    let pid = p.id().unwrap_or(0);

    tracing::info!("Process start {:?} pid {}", config.execute.executable, pid);

    let p = Arc::new(Mutex::new(p));

    let _killers_from_the_northside = {
        if let Some(deadline) = deadline {
            let p0 = p.clone();
            tokio::spawn(async move {
                sleep_until(tokio::time::Instant::now() + deadline).await;
                tracing::debug!("Start process killing");
                let result = p0.lock().await.kill().await;
                tracing::debug!("Process killed {:?}", result);
            })
        } else {
            tokio::spawn(async {})
        }
    };

    if let Some(log_config) = &config.log {
        let log_stdout_name = format!("{start_date}-{pid}-stdout.log");
        let log_stderr_name = format!("{start_date}-{pid}-stderr.log");

        let log_stdout_path = log_config.base_dir.join(log_stdout_name);
        let log_stderr_path = log_config.base_dir.join(log_stderr_name);

        let (o, e) = {
            let mut stdout = p
                .lock()
                .await
                .stdout
                .take()
                .context("Failed to attach stdout")?;
            let mut stderr = p
                .lock()
                .await
                .stderr
                .take()
                .context("Failed to attach stderr")?;

            let mut log_stdout = File::create(&log_stdout_path).await?;
            let mut log_stderr = File::create(&log_stderr_path).await?;

            let o = io::copy(&mut stdout, &mut log_stdout);
            let e = io::copy(&mut stderr, &mut log_stderr);

            join!(o, e)
        };

        if log_config.remain_only_exists && o? == 0 {
            remove_file(log_stdout_path).await?;
        }

        if log_config.remain_only_exists && e? == 0 {
            remove_file(log_stderr_path).await?;
        }
    }

    // Without log output, the lock would be held while getting the return code, so acquire and release the lock at 1 second intervals
    while (p.lock().await.try_wait()?).is_none() {
        sleep(Duration::from_secs(1)).await;
    }

    let exit_status = p.lock().await.wait().await?;
    Ok(ExecuteResult {
        pid,
        start_date,
        exit_status,
    })
}
