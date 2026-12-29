//! Exporting the open report through the system save dialog.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{AppContext as _, Context};
use sitevet::RunId;

use super::ViewModel;
use crate::model::export::{FORMATS, file_name, start_dir, write_report};
use crate::model::history::load_report;

/// How the last export went.
pub enum ExportStatus {
    Saved { path: PathBuf, label: &'static str },
    Failed(String),
}

impl ViewModel {
    /// Exports the open site's latest run.
    pub fn export(&mut self, format: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.site().map(|s| s.latest_run().id) {
            self.export_run(id, format, cx);
        }
    }

    /// Asks where to save, then renders and writes the report off the UI thread.
    pub fn export_run(&mut self, id: RunId, format: usize, cx: &mut Context<Self>) {
        self.menu = None;
        let (format, label, _, ext) = FORMATS[format];
        let have = self.reports.get(&id).cloned();
        cx.spawn(async move |this, cx| {
            let report = match have {
                Some(r) => r,
                None => match cx.background_spawn(async move { load_report(id) }).await {
                    Ok(r) => r.into(),
                    Err(e) => {
                        let _ = this.update(cx, |vm, cx| {
                            vm.exported(ExportStatus::Failed(e), cx);
                        });
                        return;
                    }
                },
            };
            let name = file_name(&report, ext);
            let Ok(dialog) = this.update(cx, |_, cx| {
                cx.prompt_for_new_path(&start_dir(), Some(&name))
            }) else {
                return;
            };
            let status = match dialog.await {
                Ok(Ok(Some(path))) => {
                    let write = write_report(report, format, path.clone());
                    match cx.background_spawn(write).await {
                        Ok(()) => ExportStatus::Saved { path, label },
                        Err(e) => {
                            ExportStatus::Failed(format!("Could not write {}: {e}", path.display()))
                        }
                    }
                }
                // Cancelled.
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(e)) => ExportStatus::Failed(e.to_string()),
            };
            let _ = this.update(cx, |vm, cx| vm.exported(status, cx));
        })
        .detach();
        cx.notify();
    }

    /// Shows how it went. A saved file's card leaves after 8 seconds without the mouse on it.
    fn exported(&mut self, status: ExportStatus, cx: &mut Context<Self>) {
        let saved = matches!(status, ExportStatus::Saved { .. });
        self.export_status = Some(status);
        self.export_hovered = false;
        self.export_count += 1;
        cx.notify();
        if !saved {
            return;
        }
        let this_one = self.export_count;
        cx.spawn(async move |this, cx| {
            let mut left = 8;
            while left > 0 {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let Ok(hovered) = this.update(cx, |vm, _| vm.export_hovered) else {
                    return;
                };
                left = if hovered { 8 } else { left - 1 };
            }
            let _ = this.update(cx, |vm, cx| {
                if vm.export_count == this_one {
                    vm.close_export(cx);
                }
            });
        })
        .detach();
    }

    pub fn close_export(&mut self, cx: &mut Context<Self>) {
        self.export_status = None;
        cx.notify();
    }
}
