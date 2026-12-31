// Copyright (c) 2026 vivo Mobile Communication Co., Ltd.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//       http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use crate::{
    devices::block::init_virtio_block,
    mm::{kernel_phys_to_virt, kernel_virt_to_phys, PhysicalAddress, VirtualAddress},
};
use alloc::alloc::{alloc_zeroed, dealloc, handle_alloc_error};
use core::{alloc::Layout, mem::size_of, ptr::NonNull};
use flat_device_tree::Fdt;
use log::{debug, error, warn};
use virtio_drivers::{
    device::blk::VirtIOBlk,
    transport::{
        mmio::{MmioError, MmioTransport, VirtIOHeader},
        DeviceType, DeviceTypeError, SomeTransport, Transport,
    },
    BufferDirection, Hal, PhysAddr, PAGE_SIZE,
};

use crate::devices::net::virtio_net_device::register_virtio_net_device;

const VIRTIO_MMIO_COMPATIBLE: &str = "virtio,mmio";
pub fn init_virtio(fdt: &Fdt) {
    find_virtio_mmio_devices(fdt);
}
fn find_virtio_mmio_devices(fdt: &Fdt) {
    for node in fdt.all_nodes() {
        if let Some(compatible) = node.compatible()
            && compatible.all().any(|c| c == VIRTIO_MMIO_COMPATIBLE)
        {
            debug!("Found VirtIO MMIO device {}", node.name);
            if let Some(region) = node.reg().next() {
                let region_size = region.size.unwrap_or(0);
                if region_size < size_of::<VirtIOHeader>() {
                    warn!(
                        "VirtIO MMIO device {} region smaller than VirtIO header size ({} < {})",
                        node.name,
                        region_size,
                        size_of::<VirtIOHeader>()
                    );
                } else {
                    let header = NonNull::new(
                        kernel_phys_to_virt(PhysicalAddress::new(region.starting_address as usize))
                            .into_raw() as *mut VirtIOHeader,
                    )
                    .unwrap();
                    // SAFETY: device tree is correct, VirtIO MMIO devices are mapped.
                    match unsafe { MmioTransport::new(header, region_size) } {
                        Err(MmioError::InvalidDeviceID(DeviceTypeError::InvalidDeviceType(0))) => {
                            warn!("Ignoring VirtIO device with zero device ID.");
                        }
                        Err(e) => {
                            warn!("Error creating VirtIO transport: {}", e);
                        }
                        Ok(mut transport) => {
                            debug!(
                                    "Detected virtio MMIO device with device type {:?}, vendor ID {:#x}, version {:?}, features {:#018x}",
                                    transport.device_type(),
                                    transport.vendor_id(),
                                    transport.version(),
                                    transport.read_device_features(),
                                );
                            init_virtio_device(transport.into());
                        }
                    }
                }
            } else {
                warn!("VirtIO MMIO device {} missing region", node.name);
            }
        }
    }
}

/// Initializes the devices that KMiri lists at boot: its machine has no device tree.
#[cfg(target_board = "kmiri")]
pub fn init_virtio_from_boot_info() {
    for (base, size) in crate::arch::virtio_mmio_devices() {
        let header = NonNull::new(
            kernel_phys_to_virt(PhysicalAddress::new(base)).into_raw() as *mut VirtIOHeader
        )
        .unwrap();
        // SAFETY: These are the registers of a virtio device over MMIO, which nothing
        // else uses.
        match unsafe { MmioTransport::new(header, size) } {
            Err(MmioError::InvalidDeviceID(DeviceTypeError::InvalidDeviceType(0))) => {
                warn!("Ignoring VirtIO device with zero device ID.");
            }
            Err(e) => {
                warn!("Error creating VirtIO transport: {}", e);
            }
            Ok(transport) => init_virtio_device(transport.into()),
        }
    }
}

/// `direction` as `kern_miri_dma_map` takes it.
#[cfg(target_board = "kmiri")]
fn dma_direction(direction: BufferDirection) -> usize {
    match direction {
        BufferDirection::DriverToDevice => 0,
        BufferDirection::DeviceToDriver => 1,
        BufferDirection::Both => 2,
    }
}

fn init_virtio_device(transport: SomeTransport<'static>) {
    match transport.device_type() {
        DeviceType::Network => {
            crate::devices::net::virtio_net_device::register_virtio_net_device(transport);
        }
        DeviceType::Block => {
            if let Err(e) = init_virtio_block(VirtIOBlk::new(transport).unwrap()) {
                error!("Failed to init virtio blk, {:?}", e);
            }
        }
        t => {
            debug!("Ignoring unsupported VirtIO device type {:?}", t);
        }
    }
}

#[derive(Debug)]
pub struct VirtioHal;

// SAFETY: VirtIO MMIO devices are mapped.
unsafe impl Hal for VirtioHal {
    fn dma_alloc(pages: usize, _direction: BufferDirection) -> (PhysAddr, NonNull<u8>) {
        debug_assert!(pages > 0);
        let layout = Layout::from_size_align(pages * PAGE_SIZE, PAGE_SIZE).unwrap();
        let vaddr = unsafe { alloc_zeroed(layout) };
        if vaddr.is_null() {
            handle_alloc_error(layout);
        }
        let paddr = kernel_virt_to_phys(VirtualAddress::new(vaddr as usize)).into_raw();
        #[cfg(target_board = "kmiri")]
        // SAFETY: The driver gives these new pages to the device.
        unsafe {
            crate::arch::kern_miri_dma_map(
                paddr,
                vaddr,
                pages * PAGE_SIZE,
                dma_direction(_direction),
            )
        };
        let vaddr = NonNull::new(vaddr).unwrap();
        (paddr, vaddr)
    }

    unsafe fn dma_dealloc(_paddr: PhysAddr, vaddr: NonNull<u8>, pages: usize) -> i32 {
        #[cfg(target_board = "kmiri")]
        // SAFETY: The device no longer uses the pages, which `dma_alloc` gave to it.
        unsafe {
            crate::arch::kern_miri_dma_unmap(_paddr, pages * PAGE_SIZE)
        };
        let layout = Layout::from_size_align(pages * PAGE_SIZE, PAGE_SIZE).unwrap();
        unsafe { dealloc(vaddr.as_ptr(), layout) };
        0
    }

    unsafe fn mmio_phys_to_virt(paddr: PhysAddr, _size: usize) -> NonNull<u8> {
        NonNull::new(kernel_phys_to_virt(PhysicalAddress::new(paddr)).into_raw() as *mut u8)
            .unwrap()
    }

    unsafe fn share(buffer: NonNull<[u8]>, _direction: BufferDirection) -> PhysAddr {
        let vaddr = buffer.as_ptr() as *mut u8 as usize;
        // Nothing to do
        let paddr = kernel_virt_to_phys(VirtualAddress::new(vaddr)).into_raw();
        #[cfg(target_board = "kmiri")]
        // SAFETY: The driver gives the buffer to the device until `unshare`.
        unsafe {
            crate::arch::kern_miri_dma_map(
                paddr,
                buffer.as_ptr().cast(),
                buffer.len(),
                dma_direction(_direction),
            )
        };
        paddr
    }

    unsafe fn unshare(_paddr: PhysAddr, _buffer: NonNull<[u8]>, _direction: BufferDirection) {
        #[cfg(target_board = "kmiri")]
        // SAFETY: The device is done with the buffer, which `share` gave to it.
        unsafe {
            crate::arch::kern_miri_dma_unmap(_paddr, _buffer.len())
        };
        // Nothing to do, as the host already has access to all memory and we didn't copy the buffer
        // anywhere else.
    }
}
