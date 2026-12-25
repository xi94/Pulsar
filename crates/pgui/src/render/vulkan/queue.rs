//! The work that the graphics card is given, and how far it has got with it.

use std::any::Any;
use std::collections::VecDeque;
use std::rc::Rc;

use ash::prelude::VkResult;
use ash::vk;

use super::commands::Commands;
use super::device::Device;

/// Gives work to the card in order. Every submission has a number, and the card counts along.
pub(super) struct Queue {
    device: Rc<Device>,
    pool: vk::CommandPool,

    /// Holds the number of the last submission that is done.
    progress: vk::Semaphore,

    /// The number of the last submission.
    submitted: u64,

    /// What the card still uses, with the number of the submission that is the last to do so.
    in_use: VecDeque<(u64, Box<dyn Any>)>,

    /// Command buffers with the number of the submission they were last used for.
    buffers: VecDeque<(u64, vk::CommandBuffer)>,
}

impl Queue {
    pub(super) fn new(device: &Rc<Device>) -> VkResult<Self> {
        let pool = vk::CommandPoolCreateInfo::default()
            .queue_family_index(device.queue_family)
            .flags(
                vk::CommandPoolCreateFlags::TRANSIENT
                    | vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
            );

        let mut counter =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);

        let semaphore = vk::SemaphoreCreateInfo::default().push_next(&mut counter);

        // SAFETY: The descriptions are only read during the calls.
        unsafe {
            Ok(Self {
                pool: device.handle.create_command_pool(&pool, None)?,
                progress: device.handle.create_semaphore(&semaphore, None)?,
                device: Rc::clone(device),
                submitted: 0,
                in_use: VecDeque::new(),
                buffers: VecDeque::new(),
            })
        }
    }

    /// Starts a list of commands to submit.
    pub(super) fn begin(&mut self) -> VkResult<Commands> {
        let done = self.done()?;
        while self
            .in_use
            .pop_front_if(|(last, _)| *last <= done)
            .is_some()
        {}

        let is_free = self.buffers.front().is_some_and(|&(used, _)| used <= done);

        let buffer = match self.buffers.pop_front_if(|_| is_free) {
            Some((_, buffer)) => buffer,
            None => self.new_buffer()?,
        };

        Commands::begin(&self.device, buffer)
    }

    fn new_buffer(&self) -> VkResult<vk::CommandBuffer> {
        let description = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.pool)
            .command_buffer_count(1);

        // SAFETY: The pool belongs to the device. The call returns as many buffers as it is asked
        // for.
        let buffers = unsafe { self.device.handle.allocate_command_buffers(&description)? };
        Ok(buffers[0])
    }

    /// Has the card carry out `commands`, and signal `finished` once it is through.
    pub(super) fn submit(
        &mut self,
        commands: Commands,
        finished: Option<vk::Semaphore>,
    ) -> VkResult<()> {
        let number = self.submitted + 1;
        let buffer = commands.end()?;
        let buffers = [vk::CommandBufferSubmitInfo::default().command_buffer(buffer)];

        let signal = |semaphore| {
            vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        };

        let signals: Vec<_> = [signal(self.progress).value(number)]
            .into_iter()
            .chain(finished.map(signal))
            .collect();

        let submission = vk::SubmitInfo2::default()
            .command_buffer_infos(&buffers)
            .signal_semaphore_infos(&signals);

        // SAFETY: The commands are complete, and what they use is kept until the card is done.
        unsafe {
            self.device.handle.queue_submit2(
                self.device.queue,
                &[submission],
                vk::Fence::null(),
            )?;
        }

        self.submitted = number;
        self.buffers.push_back((number, buffer));

        Ok(())
    }

    /// Keeps `item` until the card has done everything that was submitted so far.
    pub(super) fn release(&mut self, item: impl Any) {
        self.in_use.push_back((self.submitted, Box::new(item)));
    }

    /// Waits until everything that was submitted is done, and lets go of what it needed.
    pub(super) fn finish(&mut self) -> VkResult<()> {
        let semaphores = [self.progress];
        let values = [self.submitted];

        let wait = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);

        // SAFETY: The semaphore belongs to the device, and there is one value for it. A lost device
        // ends the wait with an error.
        unsafe { self.device.handle.wait_semaphores(&wait, u64::MAX)? };

        self.in_use.clear();
        Ok(())
    }

    fn done(&self) -> VkResult<u64> {
        // SAFETY: The semaphore belongs to the device and counts.
        unsafe {
            self.device
                .handle
                .get_semaphore_counter_value(self.progress)
        }
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.device.wait_until_idle();

        // SAFETY: The card is done with all of it, and the command buffers go with their pool.
        unsafe {
            self.device.handle.destroy_semaphore(self.progress, None);
            self.device.handle.destroy_command_pool(self.pool, None);
        }
    }
}
