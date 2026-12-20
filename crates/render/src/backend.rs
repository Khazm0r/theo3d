//! Backend selection never changes geometry, the pass or the quality budget.
//! Driver discovery is opt-in. The deterministic CPU path needs no loader.
use crate::{Error, Image, Look, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    #[default]
    Cpu,
    Gpu,
    Auto,
}
impl FromStr for Device {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            "auto" => Ok(Self::Auto),
            _ => Err(Error::invalid("device", "expected cpu, gpu or auto")),
        }
    }
}

/// Probe hardware without creating a compute pipeline or a window.
pub fn devices() -> Value {
    #[cfg(feature = "gpu")]
    {
        crate::gpu::devices()
    }
    #[cfg(not(feature = "gpu"))]
    {
        json!({"cpu":true,"gpu_build":false,"adapters":[]})
    }
}

pub(crate) fn cpu_report() -> Value {
    json!({"device":"cpu","backend":"native","precision":"f64"})
}

pub(crate) fn choose(
    look: &Look,
    #[cfg(feature = "gpu")] gpu: impl FnOnce() -> Result<Image>,
    cpu: impl FnOnce() -> Result<Image>,
) -> Result<Image> {
    if look.device == Device::Cpu {
        return cpu();
    }
    #[cfg(not(feature = "gpu"))]
    let gpu = || -> Result<Image> {
        Err(Error::invalid(
            "device",
            "built without GPU support, enable the gpu Cargo feature or use cpu",
        ))
    };
    match gpu() {
        Ok(mut im) => {
            im.renderer["requested"] = json!(if look.device == Device::Gpu {
                "gpu"
            } else {
                "auto"
            });
            Ok(im)
        }
        Err(e) if look.device == Device::Auto => {
            let mut im = cpu()?;
            im.renderer["requested"] = json!("auto");
            im.renderer["fallback"] = json!(e.to_string().chars().take(360).collect::<String>());
            Ok(im)
        }
        Err(e) => Err(e),
    }
}
