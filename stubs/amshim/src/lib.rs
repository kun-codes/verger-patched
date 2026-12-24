#![allow(clippy::missing_safety_doc)]
pub mod alpc;
pub mod apiinfo;
pub mod dcomp;
pub mod dwrite;
pub mod geom;
pub mod keep;
pub mod glob;
pub mod mui;
pub mod resample;
#[cfg(windows)]
pub mod appcontainer;
#[cfg(windows)]
pub mod appdata;
#[cfg(windows)]
pub mod storage;
#[cfg(windows)]
pub mod designmode;
#[cfg(windows)]
pub mod res;
#[cfg(windows)]
pub mod pointer;
#[cfg(windows)]
pub mod screen;
#[cfg(windows)]
pub mod artwork;
#[cfg(windows)]
pub mod heapbase;
#[cfg(windows)]
pub mod scaler;
pub mod surfaces;
pub mod emptylist;
#[cfg(windows)]
pub mod pkgmgr;
#[cfg(windows)]
pub mod folders;
#[cfg(windows)]
pub mod strvec;
#[cfg(windows)]
pub mod dqueue;
#[cfg(windows)]
pub mod dataprot;
#[cfg(windows)]
pub mod crypto;
#[cfg(windows)]
pub mod resmgr;
#[cfg(windows)]
pub mod activation;
#[cfg(windows)]
pub mod smtc;
#[cfg(windows)]
pub mod http;
#[cfg(windows)]
pub mod ctxcb;
#[cfg(windows)]
pub mod rpc;
#[cfg(windows)]
pub mod json;
#[cfg(windows)]
pub mod xml;
#[cfg(windows)]
pub mod logging;
#[cfg(windows)]
pub mod mfengine;
#[cfg(windows)]
pub mod agileref;
pub mod uri;
#[cfg(windows)]
pub mod uriescape;
#[cfg(windows)]
pub mod deferral;
#[cfg(windows)]
pub mod audio;
pub mod numfmt;
pub mod datawriter;
pub mod xmltree;
pub mod settingsfile;
pub mod pointerconv;
pub mod ninput;
#[cfg(windows)]
pub mod scrollanim;
pub mod codec;
pub mod httpcore;
#[cfg(windows)]
pub mod com;
#[cfg(windows)]
pub mod coreapp;
#[cfg(windows)]
pub mod coremsg;
#[cfg(windows)]
pub mod d2d;
#[cfg(windows)]
pub mod d2dmesh;
#[cfg(windows)]
pub mod d3d;
#[cfg(windows)]
pub mod diag;
#[cfg(windows)]
pub mod uisettings;
#[cfg(windows)]
pub mod extend;
#[cfg(windows)]
pub mod package;
#[cfg(windows)]
pub mod dragdrop;

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn DllGetActivationFactory(class: *mut std::ffi::c_void, out: *mut *mut com::Obj) -> com::Hr {
    ctxcb::install();
    json::extend();
    pin_windowing_core();
    uriescape::hook();
    let fac = match com::hstring_to_string(class).as_str() {
        "Windows.ApplicationModel.Core.CoreApplication" => coreapp::factory(class),
        "Windows.Globalization.Language" => glob::factory(class),
        "Windows.Globalization.ApplicationLanguages" => glob::app_languages_factory(class),
        "Windows.System.DispatcherQueueController" => dqueue::factory(class),
        "Windows.System.DispatcherQueue" => dqueue::queue_statics_factory(),
        "Windows.Security.DataProtection.UserDataProtectionManager" => dataprot::factory(),
        "Windows.Security.Cryptography.CryptographicBuffer" => crypto::buffer_factory(),
        "Windows.ApplicationModel.Resources.Core.ResourceManager" => resmgr::factory(),
        "Windows.ApplicationModel.Resources.Core.ResourceContext" => resmgr::context_factory(),
        "Windows.ApplicationModel.AppInstance" => activation::app_instance_factory(class),
        "Windows.Media.SystemMediaTransportControls" => smtc::factory(class),
        "Windows.Security.Cryptography.Core.HashAlgorithmNames" => crypto::names_factory(),
        "Windows.Security.Cryptography.Core.HashAlgorithmProvider" => crypto::provider_factory(),
        "Windows.Foundation.Metadata.ApiInformation" => apiinfo::factory(class),
        "Windows.UI.ViewManagement.UISettings" => uisettings::factory(class),
        "Windows.ApplicationModel.Package" => package::factory(class),
        "Windows.Storage.ApplicationData" => appdata::factory(),
        "Windows.Storage.StorageFile" => storage::factory(class),
        "Windows.Storage.FileIO" => storage::fileio_factory(),
        "Windows.Storage.Streams.DataWriter" => datawriter::factory(),
        "Windows.Foundation.Deferral" => deferral::factory(),
        "Windows.ApplicationModel.DesignMode" => designmode::factory(class),
        "Windows.Management.Deployment.PackageManager" => pkgmgr::factory(class),
        n if n.starts_with("Windows.ApplicationModel.DataTransfer.DragDrop.Core.") => dragdrop::factory(n),
        n if n.starts_with("Windows.Web.Http.") => http::factory(n),
        n if n.starts_with("Windows.Data.Xml.Dom.") => xml::factory(n),
        n if n.starts_with("Windows.Foundation.Diagnostics.") => logging::factory(n),
        n if n.starts_with("Windows.Globalization.NumberFormatting.") => numfmt::factory(n),
        _ => std::ptr::null_mut(),
    };
    *out = fac;
    if fac.is_null() { com::CLASS_NOT_REGISTERED } else { com::S_OK }
}

#[cfg(windows)]
fn pin_windowing_core() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static PINNED: AtomicBool = AtomicBool::new(false);
    #[link(name = "kernel32")]
    extern "system" { fn GetModuleHandleExW(flags: u32, name: *const u16, out: *mut *mut std::ffi::c_void) -> i32; }
    if PINNED.load(Ordering::Relaxed) { return; }
    let name: Vec<u16> = "Microsoft.UI.Windowing.Core.dll\0".encode_utf16().collect();
    let mut h = std::ptr::null_mut();
    if unsafe { GetModuleHandleExW(1, name.as_ptr(), &mut h) } != 0 { PINNED.store(true, Ordering::Relaxed); }
}

#[cfg(windows)]
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> com::Hr { 1 }

#[cfg(windows)]
#[no_mangle]
pub extern "system" fn DllMain(_h: *mut std::ffi::c_void, reason: u32, _r: *mut std::ffi::c_void) -> i32 {
    if reason == 1 {
        diag::init();
        res::init();
        unsafe { screen::init() };
        std::thread::spawn(|| unsafe { let mut cookie = std::ptr::null_mut(); CoIncrementMTAUsage(&mut cookie); });
    }
    1
}
#[cfg(windows)]
#[link(name = "ole32")]
extern "system" { fn CoIncrementMTAUsage(cookie: *mut *mut std::ffi::c_void) -> com::Hr; }
