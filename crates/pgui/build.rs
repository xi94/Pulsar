//! Compiles the Direct3D shaders, so programs neither carry a shader compiler nor wait for one.

use std::env;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");

    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        direct3d::compile_shaders()?;
    }

    Ok(())
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "the shader compiler is a C function")]
mod direct3d {
    use std::env;
    use std::error::Error;
    use std::ffi::{CStr, CString};
    use std::fs;
    use std::path::PathBuf;

    use windows::Win32::Graphics::Direct3D::Fxc::{
        D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCOMPILE_WARNINGS_ARE_ERRORS, D3DCompile,
    };
    use windows::Win32::Graphics::Direct3D::ID3DBlob;
    use windows::core::PCSTR;

    const SOURCE: &str = "src/render/direct3d/shaders.hlsl";

    const VERTEX_SHADERS: [&str; 3] = ["vs_main", "vs_particle", "vs_fullscreen"];

    const PIXEL_SHADERS: [&str; 11] = [
        "ps_solid",
        "ps_textured",
        "ps_color_picker",
        "ps_shadow",
        "ps_backdrop",
        "ps_backdrop_blur",
        "ps_snow",
        "ps_rain",
        "ps_resolve",
        "ps_downsample",
        "ps_blur",
    ];

    pub(crate) fn compile_shaders() -> Result<(), Box<dyn Error>> {
        println!("cargo::rerun-if-changed={SOURCE}");

        let source = fs::read_to_string(SOURCE)?;
        let folder = PathBuf::from(env::var("OUT_DIR")?);

        let vertex_shaders = VERTEX_SHADERS.map(|entry_point| (entry_point, c"vs_5_0"));
        let pixel_shaders = PIXEL_SHADERS.map(|entry_point| (entry_point, c"ps_5_0"));

        for (entry_point, target) in vertex_shaders.into_iter().chain(pixel_shaders) {
            let code = compile(&source, entry_point, target)?;
            fs::write(folder.join(entry_point).with_extension("dxbc"), code)?;
        }

        Ok(())
    }

    fn compile(source: &str, entry_point: &str, target: &CStr) -> Result<Vec<u8>, Box<dyn Error>> {
        let name = CString::new(entry_point)?;
        let mut code: Option<ID3DBlob> = None;
        let mut messages: Option<ID3DBlob> = None;

        // SAFETY: Every pointer is valid for the call, and the source's length goes with it.
        let result = unsafe {
            D3DCompile(
                source.as_ptr().cast(),
                source.len(),
                PCSTR::null(),
                None,
                None,
                PCSTR(name.as_ptr().cast()),
                PCSTR(target.as_ptr().cast()),
                D3DCOMPILE_OPTIMIZATION_LEVEL3 | D3DCOMPILE_WARNINGS_ARE_ERRORS,
                0,
                &raw mut code,
                Some(&raw mut messages),
            )
        };

        match (result, code) {
            (Ok(()), Some(code)) => Ok(bytes_of(&code)),
            (result, _) => {
                let messages = messages.map_or_default(|blob| bytes_of(&blob));
                Err(format!(
                    "{entry_point} does not compile: {result:?}\n{}",
                    String::from_utf8_lossy(&messages)
                )
                .into())
            }
        }
    }

    fn bytes_of(blob: &ID3DBlob) -> Vec<u8> {
        // SAFETY: The pointer and the size describe the blob's own memory, which lives as long as
        // it.
        unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
            .to_vec()
    }
}

#[cfg(not(windows))]
mod direct3d {
    use std::error::Error;

    pub(crate) fn compile_shaders() -> Result<(), Box<dyn Error>> {
        Err("the Direct3D shaders can only be compiled on Windows".into())
    }
}
