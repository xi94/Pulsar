//! The driver and the graphics card that everything is made with.

use std::sync::{Arc, OnceLock};

use crate::error::GraphicsError;
use crate::platform::NativeHandle;
use crate::render::renderer::GraphicsApi;

/// A graphics card, opened through one of the drivers that wgpu can talk to.
pub(super) struct Device {
    pub(super) handle: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) name: String,

    pub(super) adapter: wgpu::Adapter,
    instance: wgpu::Instance,

    failure: Failure,
}

impl Device {
    /// Opens a card that can draw into `window`, and returns the driver's view of the window too.
    pub(super) fn open(
        api: GraphicsApi,
        window: &NativeHandle,
    ) -> Result<(Self, wgpu::Surface<'static>), GraphicsError> {
        let mut description =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone())).with_env();

        description.backends = drivers(api);
        description.flags = wgpu::InstanceFlags::from_build_config().with_env();

        let instance = wgpu::Instance::new(description);
        let window = instance.create_surface(window.clone())?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&window),
            apply_limit_buckets: false,
        }))?;

        let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());

        let request = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("pgui device"),
            required_limits: limits,
            // The default reserves blocks that are made for games, hundreds of megabytes large.
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..wgpu::DeviceDescriptor::default()
        });

        let (handle, queue) = pollster::block_on(request)?;

        let device = Self {
            failure: Failure::watch(&handle),
            handle,
            queue,
            name: adapter.get_info().name,
            adapter,
            instance,
        };

        Ok((device, window))
    }

    /// The driver's view of another window.
    pub(super) fn window_surface(
        &self,
        window: &NativeHandle,
    ) -> Result<wgpu::Surface<'static>, GraphicsError> {
        Ok(self.instance.create_surface(window.clone())?)
    }

    /// Fails once anything has gone wrong. Most calls have no result of their own, so this has to
    /// follow the ones that matter.
    pub(super) fn check(&self) -> Result<(), GraphicsError> {
        self.failure.check()
    }
}

/// The first thing that went wrong with a device. It never goes away again, because nobody knows
/// what the device still has after it.
#[derive(Debug, Clone, Default)]
struct Failure(Arc<OnceLock<String>>);

impl Failure {
    /// Takes note of everything that `device` reports from now on. Without this, wgpu ends the
    /// program at the first error.
    fn watch(device: &wgpu::Device) -> Self {
        let failure = Self::default();

        let loss = failure.clone();
        device.set_device_lost_callback(move |reason, message| {
            loss.record(format!("the device is lost ({reason:?}): {message}"));
        });

        let error = failure.clone();
        device.on_uncaptured_error(Arc::new(move |reported: wgpu::Error| {
            error.record(reported.to_string());
        }));

        failure
    }

    /// Keeps `reason` if it is the first. The driver calls this from any thread.
    fn record(&self, reason: String) {
        // What comes after the first is most likely caused by it.
        if let Err(reason) = self.0.set(reason) {
            tracing::debug!(reason, "another graphics error");
        }
    }

    fn check(&self) -> Result<(), GraphicsError> {
        match self.0.get() {
            Some(reason) => Err(reason.clone().into()),
            None => Ok(()),
        }
    }
}

fn drivers(api: GraphicsApi) -> wgpu::Backends {
    match api {
        GraphicsApi::Native if cfg!(target_os = "macos") => wgpu::Backends::METAL,
        GraphicsApi::Native | GraphicsApi::Vulkan => wgpu::Backends::VULKAN,
        GraphicsApi::OpenGl => wgpu::Backends::GL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_that_failed_stays_failed() {
        let failure = Failure::default();
        assert!(failure.check().is_ok());

        failure.record("the first".into());
        failure.record("the second".into());

        for _ in 0..2 {
            let error = failure.check().expect_err("something went wrong");
            assert_eq!(error.to_string(), "the first");
        }
    }

    #[test]
    fn an_error_does_not_end_the_program() {
        let instance = wgpu::Instance::default();
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default());

        // Not every machine that runs the tests has a graphics card.
        let Ok(adapter) = pollster::block_on(adapter) else {
            return;
        };

        let (device, _queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("the card can be opened");

        let failure = Failure::watch(&device);
        assert!(failure.check().is_ok());

        let _refused = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::MAX,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });

        assert!(failure.check().is_err());
    }
}
