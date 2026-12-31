use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, CreateCoreWebView2EnvironmentWithOptions,
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2Environment8,
    ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{E_POINTER, HWND, RECT};
use windows::core::{BOOL, Error, HSTRING, Interface, PCWSTR, PWSTR, Result};

use super::WebNews;

const LANGUAGE: &str = "fr";
const ARGUMENTS: &str = "--disable-features=msWebOOUI,msPdfOOUI \
     --renderer-process-limit=2 --disk-cache-size=20971520";

type Report = Rc<dyn Fn(WebNews)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

pub struct WebPanel {
    shared: Rc<RefCell<Shared>>,
}

#[derive(Default)]
struct Shared {
    environment: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    frame: Frame,
    closed: bool,
}

impl WebPanel {
    pub const AVAILABLE: bool = true;

    pub fn open(
        parent: isize,
        folder: &Path,
        address: &str,
        report: impl Fn(WebNews) + 'static,
    ) -> Option<Self> {
        let shared = Rc::new(RefCell::new(Shared::default()));
        let report: Report = Rc::new(report);
        let parent = HWND(std::ptr::without_provenance_mut(parent.cast_unsigned()));
        prepare(parent, folder, address, &shared, &report).ok()?;
        Some(Self { shared })
    }

    pub fn place(&self, frame: Frame) {
        let mut shared = self.shared.borrow_mut();
        shared.frame = frame;
        shared.settle();
    }

    pub fn reload(&self) {
        let controller = self.shared.borrow().controller.clone();
        if let Some(controller) = controller {
            let _ = unsafe { controller.CoreWebView2().and_then(|page| page.Reload()) };
        }
    }

    pub fn processes(&self) -> Vec<u32> {
        let environment = self.shared.borrow().environment.clone();
        environment
            .and_then(|environment| processes(&environment).ok())
            .unwrap_or_default()
    }
}

impl Drop for WebPanel {
    fn drop(&mut self) {
        let controller = {
            let mut shared = self.shared.borrow_mut();
            shared.closed = true;
            shared.environment = None;
            shared.controller.take()
        };
        if let Some(controller) = controller {
            let _ = unsafe { controller.Close() };
        }
    }
}

impl Shared {
    fn settle(&self) {
        let Some(controller) = &self.controller else {
            return;
        };
        let Frame {
            left,
            top,
            width,
            height,
        } = self.frame;
        let visible = width > 0 && height > 0;
        unsafe {
            if visible {
                let _ = controller.SetBounds(RECT {
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                });
            }
            let _ = controller.SetIsVisible(visible);
        }
    }
}

fn prepare(
    parent: HWND,
    folder: &Path,
    address: &str,
    shared: &Rc<RefCell<Shared>>,
    report: &Report,
) -> Result<()> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_language(LANGUAGE.to_owned());
        options.set_additional_browser_arguments(ARGUMENTS.to_owned());
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (address, shared, report) = (HSTRING::from(address), Rc::clone(shared), Rc::clone(report));
    let ready = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |outcome, environment| {
            let failure = Rc::clone(&report);
            let begun = outcome
                .and_then(|()| environment.ok_or_else(missing))
                .and_then(|environment| build(parent, &environment, address, shared, report));
            if let Err(error) = begun {
                failure(WebNews::Failed(reason(&error)));
            }
            Ok(())
        },
    ));
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(folder),
            &options,
            &ready,
        )
    }
}

fn build(
    parent: HWND,
    environment: &ICoreWebView2Environment,
    address: HSTRING,
    shared: Rc<RefCell<Shared>>,
    report: Report,
) -> Result<()> {
    if shared.borrow().closed {
        return Ok(());
    }
    shared.borrow_mut().environment = Some(environment.clone());
    let ready = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |outcome, controller| {
            let failure = Rc::clone(&report);
            let begun = outcome
                .and_then(|()| controller.ok_or_else(missing))
                .and_then(|controller| start(controller, &address, &shared, &report));
            if let Err(error) = begun {
                failure(WebNews::Failed(reason(&error)));
            }
            Ok(())
        },
    ));
    unsafe { environment.CreateCoreWebView2Controller(parent, &ready) }
}

fn start(
    controller: ICoreWebView2Controller,
    address: &HSTRING,
    shared: &Rc<RefCell<Shared>>,
    report: &Report,
) -> Result<()> {
    if shared.borrow().closed {
        return unsafe { controller.Close() };
    }
    let page = unsafe { controller.CoreWebView2() }?;
    restrain(&page)?;
    follow(&page, report)?;
    {
        let mut shared = shared.borrow_mut();
        shared.controller = Some(controller.clone());
        shared.settle();
    }
    unsafe {
        page.Navigate(address)?;
        let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    }
    Ok(())
}

fn restrain(page: &ICoreWebView2) -> Result<()> {
    unsafe {
        let settings = page.Settings()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)
    }
}

fn follow(page: &ICoreWebView2, report: &Report) -> Result<()> {
    let mut token = 0;
    let started = Rc::clone(report);
    let starting = NavigationStartingEventHandler::create(Box::new(move |_, details| {
        let Some(details) = details else {
            return Ok(());
        };
        let address = read(|text| unsafe { details.Uri(text) })?;
        match host_of(&address) {
            Some(host) => started(WebNews::Loading(host.to_owned())),
            None if address == "about:blank" => {}
            None => unsafe { details.SetCancel(true) }?,
        }
        Ok(())
    }));
    let finished = Rc::clone(report);
    let completed = NavigationCompletedEventHandler::create(Box::new(move |_, details| {
        let Some(details) = details else {
            return Ok(());
        };
        let mut success = BOOL::default();
        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
        unsafe {
            details.IsSuccess(&raw mut success)?;
            details.WebErrorStatus(&raw mut status)?;
        }
        if success.as_bool() || status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
            finished(WebNews::Loaded);
        } else {
            finished(WebNews::Failed(
                "Cette page ne répond pas. Vérifie ta connexion.".to_owned(),
            ));
        }
        Ok(())
    }));
    let here = page.clone();
    let opening = NewWindowRequestedEventHandler::create(Box::new(move |_, details| {
        let Some(details) = details else {
            return Ok(());
        };
        unsafe { details.SetHandled(true) }?;
        let address = read(|text| unsafe { details.Uri(text) })?;
        if host_of(&address).is_some() {
            unsafe { here.Navigate(&HSTRING::from(address)) }?;
        }
        Ok(())
    }));
    unsafe {
        page.add_NavigationStarting(&starting, &raw mut token)?;
        page.add_NavigationCompleted(&completed, &raw mut token)?;
        page.add_NewWindowRequested(&opening, &raw mut token)
    }
}

fn processes(environment: &ICoreWebView2Environment) -> Result<Vec<u32>> {
    let list = unsafe {
        environment
            .cast::<ICoreWebView2Environment8>()?
            .GetProcessInfos()?
    };
    let mut count = 0;
    unsafe { list.Count(&raw mut count) }?;
    Ok((0..count)
        .filter_map(|index| {
            let mut process = 0;
            let found = unsafe {
                list.GetValueAtIndex(index)
                    .and_then(|entry| entry.ProcessId(&raw mut process))
            };
            found.ok().and_then(|()| u32::try_from(process).ok())
        })
        .collect())
}

fn read(action: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut text = PWSTR::null();
    action(&raw mut text)?;
    Ok(take_pwstr(text))
}

fn host_of(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then_some(host)
}

fn missing() -> Error {
    Error::from_hresult(E_POINTER)
}

fn reason(error: &Error) -> String {
    format!("La page n’a pas pu s’ouvrir : {}", error.message())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_host_is_shown() {
        assert_eq!(
            host_of("https://www.spotify.com/account?x=1"),
            Some("www.spotify.com")
        );
        assert_eq!(
            host_of("https://spotify.com@evil.example:8443/a"),
            Some("evil.example")
        );
        assert_eq!(host_of("http://www.spotify.com"), None);
        assert_eq!(host_of("file:///C:/a"), None);
        assert_eq!(host_of("https://"), None);
    }
}
