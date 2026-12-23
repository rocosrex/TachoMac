//! Reads raw values from macOS. All `unsafe` code in this crate lives here.

use std::mem::{MaybeUninit, size_of};

use libc::{integer_t, mach_msg_type_number_t, mach_port_t};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_io_kit::{
    IOObjectRelease, IORegistryEntryCreateCFProperty, IOServiceGetMatchingService,
    IOServiceMatching, io_service_t,
};

use crate::calc::{CpuTicks, VmPages};

unsafe extern "C" {
    fn mach_host_self() -> mach_port_t;
}

/// `mach_host_self` adds a port reference on every call, so obtain it once and reuse it.
pub struct Host(mach_port_t);

impl Host {
    pub fn new() -> Self {
        Self(unsafe { mach_host_self() })
    }

    pub fn cpu_ticks(&self) -> Option<CpuTicks> {
        let info: libc::host_cpu_load_info = self.statistics(libc::HOST_CPU_LOAD_INFO)?;
        let t = info.cpu_ticks;
        Some(CpuTicks {
            user: t[libc::CPU_STATE_USER as usize],
            system: t[libc::CPU_STATE_SYSTEM as usize],
            idle: t[libc::CPU_STATE_IDLE as usize],
            nice: t[libc::CPU_STATE_NICE as usize],
        })
    }

    pub fn vm_pages(&self) -> Option<VmPages> {
        let info: libc::vm_statistics64 = self.statistics(libc::HOST_VM_INFO64)?;
        Some(VmPages {
            internal: u64::from(info.internal_page_count),
            purgeable: u64::from(info.purgeable_count),
            wired: u64::from(info.wire_count),
            compressor: u64::from(info.compressor_page_count),
        })
    }

    /// `T` must be the C struct that corresponds to `flavor`, made up only of integer fields.
    fn statistics<T>(&self, flavor: libc::c_int) -> Option<T> {
        let mut info = MaybeUninit::<T>::zeroed();
        let mut count = (size_of::<T>() / size_of::<integer_t>()) as mach_msg_type_number_t;
        let result = unsafe {
            libc::host_statistics64(self.0, flavor, info.as_mut_ptr().cast(), &mut count)
        };
        (result == libc::KERN_SUCCESS).then(|| unsafe { info.assume_init() })
    }
}

pub fn page_size() -> Option<u64> {
    u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()
}

pub fn total_memory() -> Option<u64> {
    let mut value = 0u64;
    let mut len = size_of::<u64>();
    let result = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut value).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (result == 0 && value > 0).then_some(value)
}

/// IORegistry entry for the GPU driver.
pub struct Gpu(io_service_t);

impl Gpu {
    pub fn find() -> Option<Self> {
        let service = unsafe {
            let matching = IOServiceMatching(c"IOAccelerator".as_ptr())?;
            // CFMutableDictionary is a subtype of CFDictionary.
            let matching: CFRetained<CFDictionary> = CFRetained::cast_unchecked(matching);
            IOServiceGetMatchingService(0, Some(matching))
        };
        (service != 0).then_some(Self(service))
    }

    pub fn utilization(&self) -> Option<f64> {
        let key = CFString::from_static_str("PerformanceStatistics");
        let property = unsafe { IORegistryEntryCreateCFProperty(self.0, Some(&key), None, 0) }?;
        let stats = property.downcast::<CFDictionary>().ok()?;
        // Keys in an IORegistry property dictionary are always CFString.
        let stats: CFRetained<CFDictionary<CFString, CFType>> =
            unsafe { CFRetained::cast_unchecked(stats) };
        let value = stats.get(&CFString::from_static_str("Device Utilization %"))?;
        value.downcast_ref::<CFNumber>()?.as_f64()
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        IOObjectRelease(self.0);
    }
}
