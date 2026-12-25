//! The Vulkan driver and the graphics card that everything is made with.

use std::ffi::CStr;
use std::rc::Rc;

use ash::{khr, vk};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::error::GraphicsError;
use crate::platform::NativeHandle;

/// The newest version that the renderer knows. Drivers with an older one still work.
const NEWEST_VERSION: u32 = vk::make_api_version(0, 1, 4, 0);

/// The first version that draws without render passes, which the renderer relies on.
const OLDEST_VERSION: u32 = vk::API_VERSION_1_3;

const INSTANCE_EXTENSIONS: [&CStr; 2] = [khr::surface::NAME, khr::win32_surface::NAME];
const DEVICE_EXTENSIONS: [&CStr; 2] = [khr::swapchain::NAME, khr::push_descriptor::NAME];

/// The driver, which has to outlive every window that draws through it.
pub(super) struct Instance {
    entry: ash::Entry,
    handle: ash::Instance,
    pub(super) surfaces: khr::surface::Instance,
}

impl Instance {
    /// Loads the driver.
    pub(super) fn load() -> Result<Rc<Self>, GraphicsError> {
        let _no_layers = LayerBlock::new();

        // SAFETY: The library is the system's own.
        let entry = unsafe { ash::Entry::load()? };

        let application = vk::ApplicationInfo::default()
            .engine_name(c"pgui")
            .api_version(NEWEST_VERSION);

        let extensions = INSTANCE_EXTENSIONS.map(CStr::as_ptr);
        let description = vk::InstanceCreateInfo::default()
            .application_info(&application)
            .enabled_extension_names(&extensions);

        // SAFETY: Everything the description points to lives until the call returns.
        let handle = unsafe { entry.create_instance(&description, None)? };

        Ok(Rc::new(Self {
            surfaces: khr::surface::Instance::new(&entry, &handle),
            handle,
            entry,
        }))
    }

    /// The driver's view of a window.
    pub(super) fn window_surface(
        self: &Rc<Self>,
        window: &NativeHandle,
    ) -> Result<WindowSurface, GraphicsError> {
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            return Err("the window is not a Win32 window".into());
        };

        // SAFETY: Without a name, the call returns the program itself.
        let program = unsafe { GetModuleHandleW(None)? };

        let description = vk::Win32SurfaceCreateInfoKHR::default()
            .hinstance(program.0 as isize)
            .hwnd(handle.hwnd.get());

        // SAFETY: The window is alive.
        let surface = unsafe {
            khr::win32_surface::Instance::new(&self.entry, &self.handle)
                .create_win32_surface(&description, None)?
        };

        Ok(WindowSurface {
            handle: surface,
            instance: Rc::clone(self),
        })
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: Whatever was made with the instance holds on to it, so nothing is left.
        unsafe { self.handle.destroy_instance(None) };
    }
}

/// A window as the driver sees it.
pub(super) struct WindowSurface {
    pub(super) handle: vk::SurfaceKHR,
    pub(super) instance: Rc<Instance>,
}

impl Drop for WindowSurface {
    fn drop(&mut self) {
        // SAFETY: The images of the window are gone before this.
        unsafe { self.instance.surfaces.destroy_surface(self.handle, None) };
    }
}

/// Keeps the layers of other programs out while the driver loads.
///
/// Overlays and recorders have the driver load their code into every program that uses Vulkan.
/// Only the drivers' own layers are let in, which some laptops need to find the right card.
struct LayerBlock;

impl LayerBlock {
    const RULES: [(&str, &str); 2] = [
        ("VK_LOADER_LAYERS_DISABLE", "~implicit~"),
        ("VK_LOADER_LAYERS_ALLOW", "VK_LAYER_NV_*,VK_LAYER_AMD_*"),
    ];

    /// Leaves the user's own rules alone, if there are any.
    fn new() -> Option<Self> {
        let has_own_rules = Self::RULES
            .iter()
            .any(|(name, _)| std::env::var_os(name).is_some());

        if has_own_rules {
            return None;
        }

        for (name, value) in Self::RULES {
            // SAFETY: Changing the environment is safe from any thread on Windows.
            unsafe { std::env::set_var(name, value) };
        }

        Some(Self)
    }
}

impl Drop for LayerBlock {
    /// Programs that are started later would inherit the rules.
    fn drop(&mut self) {
        for (name, _) in Self::RULES {
            // SAFETY: Changing the environment is safe from any thread on Windows.
            unsafe { std::env::remove_var(name) };
        }
    }
}

/// A graphics card that can draw into a window.
struct Card {
    handle: vk::PhysicalDevice,
    properties: vk::PhysicalDeviceProperties,
    queue_family: u32,
}

impl Card {
    /// The first card that can draw into `surface`. The driver lists the one that the user prefers
    /// for this program first.
    fn for_surface(surface: &WindowSurface) -> Result<Self, GraphicsError> {
        let instance = &surface.instance.handle;

        // SAFETY: The instance is alive.
        for handle in unsafe { instance.enumerate_physical_devices()? } {
            // SAFETY: The card is one of the instance's.
            let properties = unsafe { instance.get_physical_device_properties(handle) };

            let is_real = properties.device_type != vk::PhysicalDeviceType::CPU;
            if !is_real || properties.api_version < OLDEST_VERSION {
                continue;
            }

            if !has_extensions(instance, handle)? {
                continue;
            }

            if let Some(queue_family) = queue_family(surface, handle)? {
                return Ok(Self {
                    handle,
                    properties,
                    queue_family,
                });
            }
        }

        Err("no graphics card has a driver with Vulkan 1.3".into())
    }
}

fn has_extensions(
    instance: &ash::Instance,
    card: vk::PhysicalDevice,
) -> Result<bool, GraphicsError> {
    // SAFETY: The card is one of the instance's.
    let offered = unsafe { instance.enumerate_device_extension_properties(card)? };

    Ok(DEVICE_EXTENSIONS.iter().all(|wanted| {
        offered
            .iter()
            .any(|extension| extension.extension_name_as_c_str() == Ok(*wanted))
    }))
}

/// The queues of `card` that both draw and show images in the window.
fn queue_family(
    surface: &WindowSurface,
    card: vk::PhysicalDevice,
) -> Result<Option<u32>, GraphicsError> {
    let instance = &surface.instance;

    // SAFETY: The card is one of the instance's.
    let families = unsafe {
        instance
            .handle
            .get_physical_device_queue_family_properties(card)
    };

    for (index, family) in (0..).zip(families) {
        // SAFETY: The card has this family, and the window is alive.
        let shows_images = unsafe {
            instance
                .surfaces
                .get_physical_device_surface_support(card, index, surface.handle)?
        };

        if shows_images && family.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
            return Ok(Some(index));
        }
    }

    Ok(None)
}

/// An open graphics card. Everything made with it keeps it open.
pub(super) struct Device {
    pub(super) handle: ash::Device,
    pub(super) swapchains: khr::swapchain::Device,
    pub(super) descriptors: khr::push_descriptor::Device,
    pub(super) queue: vk::Queue,
    pub(super) queue_family: u32,
    pub(super) card: vk::PhysicalDevice,
    pub(super) limits: vk::PhysicalDeviceLimits,
    pub(super) name: String,
    memory: vk::PhysicalDeviceMemoryProperties,
    _instance: Rc<Instance>,
}

impl Device {
    /// Opens the best card for drawing into `surface`.
    pub(super) fn open(surface: &WindowSurface) -> Result<Rc<Self>, GraphicsError> {
        let instance = &surface.instance.handle;
        let card = Card::for_surface(surface)?;

        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(card.queue_family)
            .queue_priorities(&[1.0])];

        let extensions = DEVICE_EXTENSIONS.map(CStr::as_ptr);

        let mut timelines = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);

        let mut drawing = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true);

        let description = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extensions)
            .push_next(&mut timelines)
            .push_next(&mut drawing);

        // SAFETY: The card has the extensions, and every driver with this version has the features.
        let (handle, memory) = unsafe {
            (
                instance.create_device(card.handle, &description, None)?,
                instance.get_physical_device_memory_properties(card.handle),
            )
        };

        // SAFETY: The device was made with one queue of this family.
        let queue = unsafe { handle.get_device_queue(card.queue_family, 0) };

        Ok(Rc::new(Self {
            swapchains: khr::swapchain::Device::new(instance, &handle),
            descriptors: khr::push_descriptor::Device::new(instance, &handle),
            queue,
            queue_family: card.queue_family,
            card: card.handle,
            limits: card.properties.limits,
            name: name_of(&card.properties),
            memory,
            handle,
            _instance: Rc::clone(&surface.instance),
        }))
    }

    /// Memory for what has these `requirements`, which nothing else shares.
    pub(super) fn allocate(
        &self,
        requirements: vk::MemoryRequirements,
        kind: vk::MemoryPropertyFlags,
        owner: &mut vk::MemoryDedicatedAllocateInfo<'_>,
    ) -> Result<vk::DeviceMemory, vk::Result> {
        let fits = |&(index, memory): &(u32, &vk::MemoryType)| {
            requirements.memory_type_bits & (1 << index) != 0
                && memory.property_flags.contains(kind)
        };

        let (index, _) = (0..)
            .zip(self.memory.memory_types_as_slice())
            .find(fits)
            .ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)?;

        let description = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(index)
            .push_next(owner);

        // SAFETY: The card has this type of memory.
        unsafe { self.handle.allocate_memory(&description, None) }
    }

    /// Waits until the card has nothing left to do.
    pub(super) fn wait_until_idle(&self) {
        // SAFETY: The device is alive, and all of its work is given to it on this thread.
        if let Err(error) = unsafe { self.handle.device_wait_idle() } {
            tracing::debug!(%error, "the graphics card did not finish its work");
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: Whatever was made with the device holds on to it, so nothing is left.
        unsafe { self.handle.destroy_device(None) };
    }
}

fn name_of(properties: &vk::PhysicalDeviceProperties) -> String {
    let name = properties.device_name_as_c_str().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
