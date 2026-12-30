use cpui::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    Rect, Ui, Waker,
};
use serde::Deserialize;
use std::{
    ffi::{c_char, c_void, CString},
    sync::{Arc, Mutex},
};

unsafe extern "C" {
    fn adelasia_symbol_rgba(pixels: *mut u8, side: usize) -> bool;
    fn adelasia_map_hide(host: *mut c_void);
    fn adelasia_map_update(
        host: *mut c_void,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        json: *const u8,
        length: usize,
        mode: i32,
        selected: *const c_char,
    );
    fn adelasia_search_place(
        query: *const c_char,
        target: *mut c_void,
        done: extern "C" fn(*mut c_void, *const u8, usize),
    );
    fn adelasia_apply_image_model(
        model: *const c_char,
        input: *const c_char,
        output: *const c_char,
        message: *mut c_char,
        capacity: usize,
    ) -> bool;
    fn adelasia_report_pdf(
        json: *const u8,
        len: usize,
        target: *mut c_void,
        done: extern "C" fn(*mut c_void, *const u8, usize),
    );
    fn adelasia_print_pdf(bytes: *const u8, length: usize) -> bool;
}

pub fn person_symbol(side: u32) -> Option<image::RgbaImage> {
    let mut buffer = vec![0; side as usize * side as usize * 4];
    // AppKit draws into a caller-owned buffer of exactly side × side RGBA pixels.
    let drawn = unsafe { adelasia_symbol_rgba(buffer.as_mut_ptr(), side as usize) };
    drawn
        .then(|| image::RgbaImage::from_raw(side, side, buffer))
        .flatten()
}

#[derive(Default)]
pub struct MapHost {
    view: Option<std::ptr::NonNull<c_void>>,
}

impl MapHost {
    pub fn bind(&mut self, ui: &Ui<'_>) {
        self.view = ui
            .window_handle()
            .ok()
            .and_then(|window| match window.as_raw() {
                RawWindowHandle::AppKit(handle) => Some(handle.ns_view),
                _ => None,
            });
    }

    pub fn hide(&self) {
        if let Some(view) = self.view {
            // The handle belongs to the current CPUI frame on the main thread.
            unsafe { adelasia_map_hide(view.as_ptr()) };
        }
    }

    pub fn show(&self, rect: Rect, dataset: &[u8], mode: i32, selected: &str) {
        if let (Some(view), Ok(selected)) = (self.view, CString::new(selected)) {
            // The bridge copies borrowed input before returning on the UI thread.
            unsafe {
                adelasia_map_update(
                    view.as_ptr(),
                    rect.x.into(),
                    rect.y.into(),
                    rect.w.into(),
                    rect.h.into(),
                    dataset.as_ptr(),
                    dataset.len(),
                    mode,
                    selected.as_ptr(),
                )
            };
        }
    }
}

#[derive(Deserialize)]
pub struct SearchPlace {
    pub name: String,
    pub summary: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Deserialize, Default)]
pub struct SearchResult {
    pub rows: Vec<SearchPlace>,
    pub error: String,
}

pub type PendingSearch = Arc<Mutex<Option<SearchResult>>>;

struct SearchTask {
    result: PendingSearch,
    wake: Waker,
}

extern "C" fn complete_search(target: *mut c_void, bytes: *const u8, len: usize) {
    // MapKit invokes the completion exactly once. It owns the JSON for the duration of this call.
    let task = unsafe { Box::from_raw(target.cast::<SearchTask>()) };
    let json = if bytes.is_null() || len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let result = serde_json::from_slice(json).unwrap_or_else(|_| SearchResult {
        error: "Risposta di Apple Maps non disponibile.".into(),
        ..SearchResult::default()
    });
    if let Ok(mut slot) = task.result.lock() {
        *slot = Some(result);
    }
    task.wake.wake();
}

pub fn search_place(query: &str, wake: Waker) -> Option<PendingSearch> {
    let query = CString::new(query.trim()).ok()?;
    let result = Arc::new(Mutex::new(None));
    let task = Box::new(SearchTask {
        result: Arc::clone(&result),
        wake,
    });
    // The bridge copies the query into NSString synchronously.
    unsafe { adelasia_search_place(query.as_ptr(), Box::into_raw(task).cast(), complete_search) };
    Some(result)
}

pub fn print_pdf(bytes: &[u8]) -> bool {
    unsafe { adelasia_print_pdf(bytes.as_ptr(), bytes.len()) }
}

pub fn apply_photo_model(
    model: &std::path::Path,
    input: &std::path::Path,
    output: &std::path::Path,
) -> crate::store::Result<()> {
    use std::{ffi::CStr, os::unix::ffi::OsStrExt};
    let model = CString::new(model.as_os_str().as_bytes())?;
    let input = CString::new(input.as_os_str().as_bytes())?;
    let output = CString::new(output.as_os_str().as_bytes())?;
    let mut message = [0 as c_char; 1024];
    // Runs off the UI thread. The bridge borrows four valid null-terminated buffers.
    let applied = unsafe {
        adelasia_apply_image_model(
            model.as_ptr(),
            input.as_ptr(),
            output.as_ptr(),
            message.as_mut_ptr(),
            message.len(),
        )
    };
    if applied {
        return Ok(());
    }
    let error = unsafe { CStr::from_ptr(message.as_ptr()) }.to_string_lossy();
    Err(if error.is_empty() {
        "Core ML non ha generato un’immagine.".into()
    } else {
        error.into_owned().into()
    })
}

pub fn report_pdf(input: &serde_json::Value) -> Vec<u8> {
    extern "C" fn collect(target: *mut c_void, bytes: *const u8, len: usize) {
        if bytes.is_null() || len == 0 {
            return;
        }
        let output = unsafe { &mut *target.cast::<Vec<u8>>() };
        output.extend_from_slice(unsafe { std::slice::from_raw_parts(bytes, len) });
    }
    let input = input.to_string();
    let mut output = Vec::new();
    unsafe {
        adelasia_report_pdf(
            input.as_ptr(),
            input.len(),
            (&mut output as *mut Vec<u8>).cast(),
            collect,
        )
    };
    output
}
