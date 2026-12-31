//! wgpu on the Vulkan device OpenXR asks for, and its swapchains.

use anyhow::{Context, Result, anyhow};
use ash::vk::{self, Handle};
use openxr as xr;
use wgpu::hal::{self, vulkan};
use winit::platform::android::activity::AndroidApp;

use super::FORMAT;

/// Keeps the picture sharp from the side.
const ANISOTROPY: f32 = 4.0;

/// `adb shell getprop debug.minimarc.<name>`
pub(super) fn property(name: &str) -> Option<f32> {
    let out = std::process::Command::new("getprop")
        .arg(format!("debug.minimarc.{name}"))
        .output()
        .ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}

pub(super) struct Device {
    pub(super) instance: xr::Instance,
    pub(super) session: xr::Session<xr::Vulkan>,
    pub(super) waiter: xr::FrameWaiter,
    pub(super) stream: xr::FrameStream<xr::Vulkan>,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    /// Pixels the runtime wants drawn for each eye, and the most it takes.
    recommended: [(u32, u32); 2],
    /// Of the time the GPU takes for the eyes.
    gpu_time: Option<xr::Path>,
    /// The real room, when the headset can show it.
    pub(super) passthrough: Option<Passthrough>,
}

pub(super) struct Passthrough {
    pub(super) layer: xr::PassthroughLayerFB,
    _feature: xr::Passthrough,
}

impl Passthrough {
    fn new(session: &xr::Session<xr::Vulkan>) -> xr::Result<Self> {
        let running = xr::PassthroughFlagsFB::IS_RUNNING_AT_CREATION;
        let feature = session.create_passthrough(running)?;
        let purpose = xr::PassthroughLayerPurposeFB::RECONSTRUCTION;
        Ok(Self {
            layer: session.create_passthrough_layer(&feature, running, purpose)?,
            _feature: feature,
        })
    }
}

fn start_metrics(instance: &xr::Instance, session: &xr::Session<xr::Vulkan>) -> Result<xr::Path> {
    let ext = instance.exts().meta_performance_metrics.context("not offered")?;
    let state = xr::sys::PerformanceMetricsStateMETA {
        ty: xr::sys::PerformanceMetricsStateMETA::TYPE,
        next: std::ptr::null(),
        enabled: true.into(),
    };
    // SAFETY: the session is alive.
    let result = unsafe { (ext.set_performance_metrics_state)(session.as_raw(), &state) };
    anyhow::ensure!(result.into_raw() >= 0, "{result}");
    Ok(instance.string_to_path("/perfmetrics_meta/app/gpu_frametime")?)
}

pub(super) fn open(app: &AndroidApp) -> Result<Device> {
    // SAFETY: the pointers stay valid for as long as the activity.
    let platform = unsafe {
        xr::AndroidPlatformInfo::new(app.vm_as_ptr().cast(), app.activity_as_ptr().cast())
    };
    // SAFETY: the Khronos loader, packaged in the APK.
    let entry = unsafe { xr::Entry::load(&platform) }.map_err(|e| anyhow!("OpenXR: {e}"))?;
    let mut extensions = xr::ExtensionSet::default();
    extensions.khr_android_create_instance = true;
    extensions.khr_vulkan_enable2 = true;
    let available = entry.enumerate_extensions()?;
    extensions.fb_passthrough = available.fb_passthrough;
    extensions.ext_hand_interaction = available.ext_hand_interaction;
    extensions.ext_hand_tracking = available.ext_hand_tracking;
    extensions.ext_hand_tracking_data_source =
        available.ext_hand_tracking && available.ext_hand_tracking_data_source;
    extensions.ext_hand_joints_motion_range =
        available.ext_hand_tracking && available.ext_hand_joints_motion_range;
    extensions.fb_hand_tracking_mesh =
        available.ext_hand_tracking && available.fb_hand_tracking_mesh;
    let can_detach =
        available.meta_detached_controllers && available.meta_simultaneous_hands_and_controllers;
    extensions.meta_detached_controllers = can_detach;
    extensions.meta_simultaneous_hands_and_controllers = can_detach;
    extensions.fb_display_refresh_rate = available.fb_display_refresh_rate;
    extensions.meta_performance_metrics = available.meta_performance_metrics;
    extensions.fb_composition_layer_settings = available.fb_composition_layer_settings;
    extensions.khr_android_thread_settings = available.khr_android_thread_settings;
    extensions.ext_performance_settings = available.ext_performance_settings;
    let can_filter =
        available.fb_swapchain_update_state && available.fb_swapchain_update_state_vulkan;
    extensions.fb_swapchain_update_state = can_filter;
    extensions.fb_swapchain_update_state_vulkan = can_filter;
    let can_pass = extensions.fb_passthrough;
    let instance = entry.create_instance(
        &xr::ApplicationInfo {
            application_name: "demarc",
            application_version: 1,
            engine_name: "minimarc",
            engine_version: 1,
            // Older ones are not offered 100 Hz.
            api_version: xr::Version::new(1, 0, 63),
        },
        &extensions,
        &[],
        &platform,
    )?;
    let system = instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)?;
    let eye = *instance
        .enumerate_view_configuration_views(system, xr::ViewConfigurationType::PRIMARY_STEREO)?
        .first()
        .context("no eyes")?;
    let recommended = [
        (eye.recommended_image_rect_width, eye.recommended_image_rect_height),
        (eye.max_image_rect_width, eye.max_image_rect_height),
    ];
    tracing::info!("eye, recommended and max: {recommended:?}");
    // Required before the session is created.
    instance.graphics_requirements::<xr::Vulkan>(system)?;

    // SAFETY: the instance and the device are created with every extension and
    // feature wgpu asks for, through the runtime, and are wgpu's to destroy.
    unsafe {
        let vk_entry = ash::Entry::load()?;
        let api_version = vk_entry
            .try_enumerate_instance_version()?
            .unwrap_or(vk::API_VERSION_1_0);
        let flags = wgpu::InstanceFlags::empty();
        let extensions = vulkan::Instance::desired_extensions(&vk_entry, api_version, flags)?;
        let names: Vec<_> = extensions.iter().map(|e| e.as_ptr()).collect();
        let app_info = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(&names);
        let get_proc_addr = std::mem::transmute::<
            vk::PFN_vkGetInstanceProcAddr,
            xr::sys::platform::VkGetInstanceProcAddr,
        >(vk_entry.static_fn().get_instance_proc_addr);
        let raw_instance = instance
            .create_vulkan_instance(system, get_proc_addr, (&raw const info).cast())?
            .map_err(|e| anyhow!("vkCreateInstance: {}", vk::Result::from_raw(e)))?;
        let vk_instance = ash::Instance::load(
            vk_entry.static_fn(),
            vk::Instance::from_raw(raw_instance as _),
        );
        let physical_device = instance.vulkan_graphics_device(system, raw_instance)?;
        let hal_instance = vulkan::Instance::from_raw(
            vk_entry,
            vk_instance,
            api_version,
            AndroidApp::sdk_version() as u32,
            None,
            extensions,
            flags,
            Default::default(),
            false,
            None,
        )?;

        let physical = vk::PhysicalDevice::from_raw(physical_device as _);
        let mut exposed = hal_instance
            .expose_adapter(physical)
            .context("wgpu cannot use the GPU")?;
        // wgpu also wants 16 bit uniforms for that, which Adrenos have not and `scene.wgsl` does without.
        let mut half = vk::PhysicalDeviceShaderFloat16Int8Features::default();
        let mut storage = vk::PhysicalDevice16BitStorageFeatures::default();
        let mut has = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut half)
            .push_next(&mut storage);
        let raw = hal_instance.shared_instance().raw_instance();
        raw.get_physical_device_features2(physical, &mut has);
        let has_uniforms = storage.uniform_and_storage_buffer16_bit_access;
        if half.shader_float16 != 0 && storage.storage_buffer16_bit_access != 0 {
            exposed.features |= wgpu::Features::SHADER_F16;
        }
        // For the room's textures, 2 samples, and `scene.wgsl`.
        let features = wgpu::Features::TEXTURE_COMPRESSION_ASTC
            | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | exposed.features & wgpu::Features::SHADER_F16;
        let limits = wgpu::Limits::downlevel_defaults()
            .using_resolution(exposed.capabilities.limits.clone());
        let extensions = exposed.adapter.required_device_extensions(features);
        let names: Vec<_> = extensions.iter().map(|e| e.as_ptr()).collect();
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&[1.0])];
        let mut vk_features = exposed
            .adapter
            .physical_device_features(&extensions, features);
        let info = vk_features.add_to_device_create(
            vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&names),
        );
        let mut next = info.p_next as *mut vk::BaseOutStructure;
        while let Some(feature) = next.as_mut() {
            if feature.s_type == vk::StructureType::PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES {
                let storage = &mut *next.cast::<vk::PhysicalDevice16BitStorageFeatures>();
                storage.uniform_and_storage_buffer16_bit_access = has_uniforms;
            }
            next = feature.p_next;
        }
        let raw_device = instance
            .create_vulkan_device(
                system,
                get_proc_addr,
                physical_device,
                (&raw const info).cast(),
            )?
            .map_err(|e| anyhow!("vkCreateDevice: {}", vk::Result::from_raw(e)))?;
        let vk_device = ash::Device::load(
            hal_instance.shared_instance().raw_instance().fp_v1_0(),
            vk::Device::from_raw(raw_device as _),
        );
        let hal_device = exposed.adapter.device_from_raw(
            vk_device,
            None,
            &extensions,
            features,
            &limits,
            &Default::default(),
            0,
            0,
        )?;
        let adapter = wgpu::Instance::from_hal::<hal::api::Vulkan>(hal_instance)
            .create_adapter_from_hal(exposed);
        let (device, queue) = adapter.create_device_from_hal(
            hal_device,
            &wgpu::DeviceDescriptor {
                label: Some("xr"),
                required_features: features,
                required_limits: limits,
                ..Default::default()
            },
        )?;

        let (session, waiter, stream) = instance.create_session::<xr::Vulkan>(
            system,
            &xr::vulkan::SessionCreateInfo {
                instance: raw_instance,
                physical_device,
                device: raw_device,
                queue_family_index: 0,
                queue_index: 0,
            },
        )?;
        let passthrough = can_pass
            .then(|| Passthrough::new(&session))
            .transpose()
            .unwrap_or_else(|e| {
                tracing::warn!("passthrough: {e}");
                None
            });
        let gpu_time = start_metrics(&instance, &session)
            .inspect_err(|e| tracing::warn!("GPU time: {e}"))
            .ok();
        Ok(Device {
            passthrough,
            instance,
            session,
            waiter,
            stream,
            device,
            queue,
            recommended,
            gpu_time,
        })
    }
}

impl Device {
    /// `adb shell setprop debug.minimarc.eye 1.0` goes before `percent`.
    pub(super) fn eye_size(&self, percent: i32) -> (u32, u32) {
        let scale = property("eye").unwrap_or(percent as f32 / 100.0);
        let [eye, most] = self.recommended;
        let side = |pixels: u32, most: u32| ((pixels as f32 * scale) as u32).clamp(1, most);
        (side(eye.0, most.0), side(eye.1, most.1))
    }

    /// The GPU's time for the last frame, in milliseconds.
    pub(super) fn gpu_time(&self) -> Option<f32> {
        let ext = self.instance.exts().meta_performance_metrics?;
        let mut counter = xr::sys::PerformanceMetricsCounterMETA {
            ty: xr::sys::PerformanceMetricsCounterMETA::TYPE,
            next: std::ptr::null(),
            counter_flags: Default::default(),
            counter_unit: xr::sys::PerformanceMetricsCounterUnitMETA::GENERIC,
            uint_value: 0,
            float_value: 0.0,
        };
        // SAFETY: the session lives as long as `self`.
        let result = unsafe {
            (ext.query_performance_metrics_counter)(self.session.as_raw(), self.gpu_time?, &mut counter)
        };
        let valid = xr::sys::PerformanceMetricsCounterFlagsMETA::FLOAT_VALUE_VALID;
        (result.into_raw() >= 0 && counter.counter_flags.contains(valid)).then_some(counter.float_value)
    }

    pub(super) fn has_passthrough(&self) -> bool {
        self.passthrough.is_some()
    }

    /// Start or pause the view of the real room, which starts out running.
    pub(super) fn run_passthrough(&self, run: bool) {
        let Some(passthrough) = &self.passthrough else {
            return;
        };
        // Not the feature: `xr::Passthrough::start` calls pause, in openxr 0.23.
        let result = if run {
            passthrough.layer.resume()
        } else {
            passthrough.layer.pause()
        };
        if let Err(e) = result {
            tracing::warn!("passthrough: {e}");
        }
    }

    /// Have the calling thread run like one that draws, and the GPU fast
    /// enough. For a session that has begun.
    pub(super) fn hurry(&self) {
        let exts = self.instance.exts();
        let session = self.session.as_raw();
        let check = |what: &str, result: xr::sys::Result| {
            if result.into_raw() < 0 {
                tracing::warn!("{what}: {result}");
            }
        };
        if let Some(ext) = exts.khr_android_thread_settings {
            let kind = xr::sys::AndroidThreadTypeKHR::RENDERER_MAIN;
            // SAFETY: the session lives as long as `self`.
            check("thread", unsafe {
                (ext.set_android_application_thread)(session, kind, libc::gettid() as u32)
            });
        }
        if let Some(ext) = exts.ext_performance_settings {
            let level = xr::sys::PerfSettingsLevelEXT::SUSTAINED_HIGH;
            for domain in [
                xr::sys::PerfSettingsDomainEXT::CPU,
                xr::sys::PerfSettingsDomainEXT::GPU,
            ] {
                // SAFETY: as above.
                check("performance", unsafe {
                    (ext.perf_settings_set_performance_level)(session, domain, level)
                });
            }
        }
    }
}

/// What a layer shows, drawn now and then: the compositor keeps the last image.
pub(super) struct Target {
    /// For each image, each mip level.
    views: Vec<Vec<wgpu::TextureView>>,
    pub(super) swapchain: xr::Swapchain<xr::Vulkan>,
    pub(super) size: (u32, u32),
}

impl Target {
    pub(super) fn new(device: &Device, size: (u32, u32)) -> Result<Self> {
        Self::with_levels(device, size, 1)
    }

    pub(super) fn with_levels(device: &Device, size: (u32, u32), levels: u32) -> Result<Self> {
        let swapchain = device.session.create_swapchain(&xr::SwapchainCreateInfo {
            create_flags: xr::SwapchainCreateFlags::EMPTY,
            usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT
                | xr::SwapchainUsageFlags::SAMPLED,
            format: vk::Format::R8G8B8A8_SRGB.as_raw() as u32,
            sample_count: 1,
            width: size.0,
            height: size.1,
            face_count: 1,
            array_size: 1,
            mip_count: levels,
        })?;
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let views = swapchain
            .enumerate_images()?
            .into_iter()
            .map(|image| {
                // SAFETY: the image is as described, is the runtime's to
                // destroy, and is acquired and released as a color attachment.
                let texture = unsafe {
                    let hal_device = device.device.as_hal::<hal::api::Vulkan>();
                    let texture = hal_device.context("not Vulkan")?.texture_from_raw(
                        vk::Image::from_raw(image as _),
                        &hal::TextureDescriptor {
                            label: Some("swapchain"),
                            size: extent,
                            mip_level_count: levels,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: FORMAT,
                            usage: wgpu::TextureUses::COLOR_TARGET,
                            memory_flags: hal::MemoryFlags::empty(),
                            view_formats: vec![],
                        },
                        Some(Box::new(|| {})),
                        vulkan::TextureMemory::External,
                    );
                    device.device.create_texture_from_hal::<hal::api::Vulkan>(
                        texture,
                        &wgpu::TextureDescriptor {
                            label: Some("swapchain"),
                            size: extent,
                            mip_level_count: levels,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: FORMAT,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            view_formats: &[],
                        },
                        wgpu::TextureUses::COLOR_TARGET,
                    )
                };
                let view = |level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                };
                Ok((0..levels).map(view).collect())
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            views,
            swapchain,
            size,
        })
    }

    /// Have the compositor blend between the mip levels.
    pub(super) fn set_trilinear(&self, device: &Device) -> Result<()> {
        let Some(ext) = device.instance.exts().fb_swapchain_update_state else {
            return Ok(());
        };
        let clamp = vk::SamplerAddressMode::CLAMP_TO_EDGE.as_raw();
        let same = vk::ComponentSwizzle::IDENTITY.as_raw();
        let state = xr::sys::SwapchainStateSamplerVulkanFB {
            ty: xr::sys::SwapchainStateSamplerVulkanFB::TYPE,
            next: std::ptr::null_mut(),
            min_filter: vk::Filter::LINEAR.as_raw(),
            mag_filter: vk::Filter::LINEAR.as_raw(),
            mipmap_mode: vk::SamplerMipmapMode::LINEAR.as_raw(),
            wrap_mode_s: clamp,
            wrap_mode_t: clamp,
            swizzle_red: same,
            swizzle_green: same,
            swizzle_blue: same,
            swizzle_alpha: same,
            max_anisotropy: ANISOTROPY,
            border_color: Default::default(),
        };
        // SAFETY: the extension's own struct, which starts with this header.
        let result =
            unsafe { (ext.update_swapchain)(self.swapchain.as_raw(), (&raw const state).cast()) };
        if result.into_raw() < 0 {
            return Err(anyhow!("swapchain filter: {result}"));
        }
        Ok(())
    }

    /// Have `draw` draw a new image.
    pub(super) fn draw(&mut self, draw: impl FnOnce(&wgpu::TextureView)) -> Result<()> {
        self.draw_levels(|views| draw(&views[0]))
    }

    pub(super) fn draw_levels(&mut self, draw: impl FnOnce(&[wgpu::TextureView])) -> Result<()> {
        let image = self.swapchain.acquire_image()?;
        self.swapchain.wait_image(xr::Duration::INFINITE)?;
        draw(&self.views[image as usize]);
        self.swapchain.release_image()?;
        Ok(())
    }
}
