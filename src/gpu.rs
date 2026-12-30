use cosmo::window::WindowOptions;
use risco::{Composition, DrawResult, MetalRenderer, MetalTarget};

pub type Present<'a> = dyn FnMut([i32; 2], f64, &Composition<'_, 1>) -> DrawResult + 'a;

pub fn run(options: WindowOptions<'_>, smoke: Option<u64>) {
    #[cfg(cosmo)]
    if cosmo::os::Os::current() != cosmo::os::Os::MacOs {
        return vulkan(options, smoke);
    }

    let mut window = cosmo::window::macos::open_metal(options).expect("open Metal window");
    // SAFETY: The view owns this layer until after the renderer and target
    // drop. The framework symbols live for the lifetime of the process.
    let mut target = unsafe { MetalTarget::new(window.layer(), |name| window.resolve(name)) }
        .expect("load Metal");
    let mut renderer =
        MetalRenderer::<1>::open_flat(&mut target, false).expect("create Metal renderer");
    println!("GPU backend {}", renderer.name().to_string_lossy());
    super::run_frames(&mut window, smoke, &mut |size, scale, scene| {
        renderer.present(size, scale, scene)
    });
    renderer.finish().expect("finish Metal commands");
}

#[cfg(cosmo)]
fn vulkan(options: WindowOptions<'_>, smoke: Option<u64>) {
    use risco::{CallingConvention, VulkanRenderer, VulkanTarget};
    let mut window = cosmo::window::vulkan::open(options).expect("open Vulkan window");
    let (w, h) = window.size();
    let abi = match cosmo::os::Os::current() {
        #[cfg(target_arch = "x86_64")]
        cosmo::os::Os::Windows => CallingConvention::Win64,
        _ => CallingConvention::C,
    };
    // SAFETY: The window outlives the target, its entry points and the renderer.
    let mut target = unsafe {
        VulkanTarget::new(window.instance(), window.surface(), abi, |name| {
            window.resolve(name)
        })
    }
    .expect("load Vulkan commands");
    let mut renderer = VulkanRenderer::<1>::open_flat(&mut target, [w as i32, h as i32])
        .expect("create Vulkan renderer");
    println!("Vulkan device {}", renderer.name().to_string_lossy());
    super::run_frames(window.events(), smoke, &mut |size, _, scene| {
        renderer.present(size, scene)
    });
}
