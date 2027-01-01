#![no_std]

use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr::{null, null_mut};

type Outcome = i32;
type Text = *mut c_void;
type Identifier = u128;

const OK: Outcome = 0;
const NOT_IMPLEMENTED: Outcome = 0x8000_4001_u32.cast_signed();
const NO_INTERFACE: Outcome = 0x8000_4002_u32.cast_signed();
const FAILED: Outcome = 0x8000_4005_u32.cast_signed();
const COMPLETED: i32 = 1;
const SHOW: i32 = 1;
const SHELL_SUCCESS: usize = 32;
const WEB: [u16; 4] = [b'h' as u16, b't' as u16, b't' as u16, b'p' as u16];

const UNKNOWN: Identifier = identifier(0, 0, 0, 0xC000_0000_0000_0046);
const AGILE: Identifier = identifier(0x94EA_2B94, 0xE9CC, 0x49E0, 0xC0FF_EE64_CA8F_5B90);
const INSPECTABLE: Identifier = identifier(0xAF86_E2E0, 0xB12D, 0x4C6A, 0x9C5A_D7AA_6510_1E90);
const ACTIVATION: Identifier = identifier(0x0000_0035, 0, 0, 0xC000_0000_0000_0046);
const LAUNCHER: Identifier = identifier(0x2771_51C3, 0x9E3E, 0x42F6, 0x91A4_5DFD_EB23_2451);
const OPERATION: Identifier = identifier(0xCDB5_EFB3, 0x5788, 0x509D, 0x9BE1_71CC_B8A3_362A);
const INFORMATION: Identifier = identifier(0x0000_0036, 0, 0, 0xC000_0000_0000_0046);

#[link(name = "combase", kind = "raw-dylib")]
unsafe extern "system" {
    fn WindowsGetStringRawBuffer(text: Text, length: *mut u32) -> *const u16;
    fn WindowsDeleteString(text: Text) -> Outcome;
}

#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ShellExecuteW(
        window: *mut c_void,
        verb: *const u16,
        file: *const u16,
        arguments: *const u16,
        folder: *const u16,
        show: i32,
    ) -> usize;
}

#[repr(C)]
struct Object<T: 'static> {
    table: &'static T,
}

#[repr(C)]
struct Base {
    query: unsafe extern "system" fn(*mut c_void, *const Identifier, *mut *const c_void) -> Outcome,
    retain: extern "system" fn(*mut c_void) -> u32,
    release: extern "system" fn(*mut c_void) -> u32,
    identifiers: unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> Outcome,
    class_name: unsafe extern "system" fn(*mut c_void, *mut Text) -> Outcome,
    trust: unsafe extern "system" fn(*mut c_void, *mut i32) -> Outcome,
}

#[repr(C)]
struct Activation {
    base: Base,
    activate: unsafe extern "system" fn(*mut c_void, *mut *const c_void) -> Outcome,
}

type OpenWithOptions =
    unsafe extern "system" fn(*mut c_void, *mut Link, *mut c_void, *mut *const c_void) -> Outcome;
type Open = unsafe extern "system" fn(*mut c_void, *mut Link, *mut *const c_void) -> Outcome;

#[repr(C)]
struct Launcher {
    base: Base,
    open_file: Open,
    open_file_with_options: OpenWithOptions,
    open_link: Open,
    open_link_with_options: OpenWithOptions,
}

#[repr(C)]
struct Operation {
    base: Base,
    set_completed: unsafe extern "system" fn(*mut c_void, *mut Handler) -> Outcome,
    completed: unsafe extern "system" fn(*mut c_void, *mut *const c_void) -> Outcome,
    results: unsafe extern "system" fn(*mut c_void, *mut u8) -> Outcome,
}

#[repr(C)]
struct Information {
    base: Base,
    id: unsafe extern "system" fn(*mut c_void, *mut u32) -> Outcome,
    status: unsafe extern "system" fn(*mut c_void, *mut i32) -> Outcome,
    error: unsafe extern "system" fn(*mut c_void, *mut Outcome) -> Outcome,
    cancel: extern "system" fn(*mut c_void) -> Outcome,
    close: extern "system" fn(*mut c_void) -> Outcome,
}

#[repr(C)]
struct Handler {
    table: *const HandlerTable,
}

#[repr(C)]
struct HandlerTable {
    unknown: [usize; 3],
    invoke: unsafe extern "system" fn(*mut Handler, *const c_void, i32) -> Outcome,
}

#[repr(C)]
struct Link {
    table: *const LinkTable,
}

type ReadText = unsafe extern "system" fn(*mut Link, *mut Text) -> Outcome;

#[repr(C)]
struct LinkTable {
    base: [usize; 6],
    absolute: ReadText,
    others: [usize; 9],
    raw: ReadText,
}

static ACTIVATION_OBJECT: Object<Activation> = Object {
    table: &Activation {
        base: base(query_factory),
        activate,
    },
};

static LAUNCHER_OBJECT: Object<Launcher> = Object {
    table: &Launcher {
        base: base(query_factory),
        open_file: refuse,
        open_file_with_options: refuse_with_options,
        open_link,
        open_link_with_options,
    },
};

static OPERATION_OBJECT: Object<Operation> = Object {
    table: &Operation {
        base: base(query_operation),
        set_completed,
        completed,
        results,
    },
};

static INFORMATION_OBJECT: Object<Information> = Object {
    table: &Information {
        base: base(query_operation),
        id,
        status,
        error,
        cancel: nothing,
        close: nothing,
    },
};

#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetActivationFactory(
    _class: Text,
    factory: *mut *const c_void,
) -> Outcome {
    unsafe { factory.write(address(&ACTIVATION_OBJECT)) };
    OK
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> Outcome {
    1
}

#[unsafe(no_mangle)]
extern "system" fn _DllMainCRTStartup(_module: *mut c_void, _reason: u32, _: *mut c_void) -> i32 {
    1
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

const fn identifier(first: u32, second: u16, third: u16, rest: u64) -> Identifier {
    first as u128
        | (second as u128) << 32
        | (third as u128) << 48
        | (rest.swap_bytes() as u128) << 64
}

const fn base(
    query: unsafe extern "system" fn(*mut c_void, *const Identifier, *mut *const c_void) -> Outcome,
) -> Base {
    Base {
        query,
        retain: count,
        release: count,
        identifiers,
        class_name,
        trust,
    }
}

fn address<T>(object: &'static Object<T>) -> *const c_void {
    (&raw const *object).cast()
}

unsafe fn answer(target: *mut *const c_void, object: Option<*const c_void>) -> Outcome {
    unsafe { target.write(object.unwrap_or(null())) };
    if object.is_some() { OK } else { NO_INTERFACE }
}

unsafe extern "system" fn query_factory(
    _this: *mut c_void,
    wanted: *const Identifier,
    target: *mut *const c_void,
) -> Outcome {
    let object = match unsafe { wanted.read_unaligned() } {
        UNKNOWN | AGILE | INSPECTABLE | ACTIVATION => Some(address(&ACTIVATION_OBJECT)),
        LAUNCHER => Some(address(&LAUNCHER_OBJECT)),
        _ => None,
    };
    unsafe { answer(target, object) }
}

unsafe extern "system" fn query_operation(
    _this: *mut c_void,
    wanted: *const Identifier,
    target: *mut *const c_void,
) -> Outcome {
    let object = match unsafe { wanted.read_unaligned() } {
        UNKNOWN | AGILE | INSPECTABLE | OPERATION => Some(address(&OPERATION_OBJECT)),
        INFORMATION => Some(address(&INFORMATION_OBJECT)),
        _ => None,
    };
    unsafe { answer(target, object) }
}

extern "system" fn count(_this: *mut c_void) -> u32 {
    1
}

extern "system" fn nothing(_this: *mut c_void) -> Outcome {
    OK
}

unsafe extern "system" fn identifiers(
    _this: *mut c_void,
    count: *mut u32,
    list: *mut *mut c_void,
) -> Outcome {
    unsafe {
        count.write(0);
        list.write(null_mut());
    }
    OK
}

unsafe extern "system" fn class_name(_this: *mut c_void, name: *mut Text) -> Outcome {
    unsafe { name.write(null_mut()) };
    OK
}

unsafe extern "system" fn trust(_this: *mut c_void, level: *mut i32) -> Outcome {
    unsafe { level.write(0) };
    OK
}

unsafe extern "system" fn activate(_this: *mut c_void, target: *mut *const c_void) -> Outcome {
    unsafe { target.write(null()) };
    NOT_IMPLEMENTED
}

unsafe extern "system" fn refuse(
    _this: *mut c_void,
    _file: *mut Link,
    target: *mut *const c_void,
) -> Outcome {
    unsafe { target.write(null()) };
    NOT_IMPLEMENTED
}

unsafe extern "system" fn refuse_with_options(
    this: *mut c_void,
    file: *mut Link,
    _options: *mut c_void,
    target: *mut *const c_void,
) -> Outcome {
    unsafe { refuse(this, file, target) }
}

unsafe extern "system" fn open_link(
    _this: *mut c_void,
    link: *mut Link,
    target: *mut *const c_void,
) -> Outcome {
    let opened = unsafe {
        let table = &*(*link).table;
        open(link, table.absolute) || open(link, table.raw)
    };
    let object = if opened {
        address(&OPERATION_OBJECT)
    } else {
        null()
    };
    unsafe { target.write(object) };
    if opened { OK } else { FAILED }
}

unsafe extern "system" fn open_link_with_options(
    this: *mut c_void,
    link: *mut Link,
    _options: *mut c_void,
    target: *mut *const c_void,
) -> Outcome {
    unsafe { open_link(this, link, target) }
}

unsafe fn open(link: *mut Link, read: ReadText) -> bool {
    let mut text = null_mut();
    unsafe {
        if read(link, &raw mut text) != OK {
            return false;
        }
        let characters = WindowsGetStringRawBuffer(text, null_mut());
        let opened = is_web(characters)
            && ShellExecuteW(null_mut(), null(), characters, null(), null(), SHOW) > SHELL_SUCCESS;
        WindowsDeleteString(text);
        opened
    }
}

unsafe fn is_web(characters: *const u16) -> bool {
    WEB.iter()
        .enumerate()
        .all(|(place, letter)| unsafe { characters.add(place).read() } == *letter)
}

unsafe extern "system" fn set_completed(this: *mut c_void, handler: *mut Handler) -> Outcome {
    if handler.is_null() {
        return OK;
    }
    unsafe { ((*(*handler).table).invoke)(handler, this, COMPLETED) }
}

unsafe extern "system" fn completed(_this: *mut c_void, handler: *mut *const c_void) -> Outcome {
    unsafe { handler.write(null()) };
    OK
}

unsafe extern "system" fn results(_this: *mut c_void, opened: *mut u8) -> Outcome {
    unsafe { opened.write(1) };
    OK
}

unsafe extern "system" fn id(_this: *mut c_void, id: *mut u32) -> Outcome {
    unsafe { id.write(1) };
    OK
}

unsafe extern "system" fn status(_this: *mut c_void, status: *mut i32) -> Outcome {
    unsafe { status.write(COMPLETED) };
    OK
}

unsafe extern "system" fn error(_this: *mut c_void, error: *mut Outcome) -> Outcome {
    unsafe { error.write(OK) };
    OK
}
