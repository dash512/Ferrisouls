//! This module contains a custom implementation of Microsoft's DXGI formats, most notably being an enum; `DxgiFormat`.
//! 
//! For more information, see:
//! -----
//! [Dxgi Enum](https://learn.microsoft.com/en-us/windows/win32/api/dxgiformat/ne-dxgiformat-dxgi_format)
//! 
//! [Block Compression Info](https://learn.microsoft.com/en-us/windows/win32/direct3d11/texture-block-compression-in-direct3d-11)
//! 
//! [More About BCn Formats](https://www.reedbeta.com/blog/understanding-bcn-texture-compression-formats)

use crate::errors::FerrisoulsError::{self, FormatNotFound};


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatInfo {
    Linear {
        bits_per_texel: u8, // logical/storage bits per texel
        bytes_per_texel: u8,
    },

    Packed {
        bits_per_texel: u8, // logical/storage bits per texel
        bytes_per_unit: u8,
        texels_per_unit: u8,
    },

    BlockCompressed {
        bits_per_texel: u8, // logical/storage bits per texel
        bytes_per_block: u8, // bytes occupied by one storage unit
        block_width: u8,
        block_height: u8,
    },

    Planar // requires special implementation
}

impl FormatInfo {
    ///Returns tuple of `(bits_per_texel, bytes_per_block, texels_per_block)`.
    pub fn to_tuple(&self) -> Result<(u8, u8, u8), &str> {
        match self {
            Self::Linear{bits_per_texel, bytes_per_texel} => {
                Ok((*bits_per_texel, *bytes_per_texel, 1))
            },
            Self::Packed{bits_per_texel, bytes_per_unit, texels_per_unit} => {
                Ok((*bits_per_texel, *bytes_per_unit, *texels_per_unit))
            },
            Self::BlockCompressed{bits_per_texel, bytes_per_block, block_width, block_height} => {
                Ok((*bits_per_texel, *bytes_per_block, *block_width*block_height))
            },
            Self::Planar => Err("Planar types require specific implementation.")
        }
    }

    pub fn block_dimensions(&self) -> (u8, u8) {
        match self {
            Self::BlockCompressed {
                block_width,
                block_height,
                ..
            } => (*block_width, *block_height),

            _ => (1, 1),
        }
    }

    ///Output size in bytes for the padded block grid, overflow-checked.
    pub fn linear_size(&self, width: u32, height: u32) -> Option<usize> {
        let (bpb, bw, bh) = match self {
            Self::BlockCompressed {bytes_per_block, block_width, block_height,..} => 
                (*bytes_per_block as u32, *block_width as u32, *block_height as u32),
            _=> { return None }
        };

        let sx = (width / bw) as usize;
        let sy = (height / bw) as usize;
        sx.checked_mul(sy)?.checked_mul(bpb as usize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DxgiFormat {
    name: &'static str,
    value: u8, // dxgi ID as per microsoft
    description: &'static str,
    info: FormatInfo
}

impl DxgiFormat {
    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-
    // Type def start
    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-

    pub const UNKNOWN: DxgiFormat = DxgiFormat {
        name: "UNKNOWN",
        value: 0,
        description: "The format is not known.",
        info: FormatInfo::Linear {
            bits_per_texel: 0,
            bytes_per_texel: 0,
        },
    };

    pub const R32G32B32A32_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32G32B32A32_TYPELESS",
        value: 1,
        description: "A four-component, 128-bit typeless format that supports 32 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 128,
            bytes_per_texel: 16,
        },
    };

    pub const R32G32B32A32_FLOAT: DxgiFormat = DxgiFormat {
        name: "R32G32B32A32_FLOAT",
        value: 2,
        description: "A four-component, 128-bit floating-point format that supports 32 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 128,
            bytes_per_texel: 16,
        },
    };

    pub const R32G32B32A32_UINT: DxgiFormat = DxgiFormat {
        name: "R32G32B32A32_UINT",
        value: 3,
        description: "A four-component, 128-bit unsigned-integer format that supports 32 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 128,
            bytes_per_texel: 16,
        },
    };

    pub const R32G32B32A32_SINT: DxgiFormat = DxgiFormat {
        name: "R32G32B32A32_SINT",
        value: 4,
        description: "A four-component, 128-bit signed-integer format that supports 32 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 128,
            bytes_per_texel: 16,
        },
    };

    pub const R32G32B32_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32G32B32_TYPELESS",
        value: 5,
        description: "A three-component, 96-bit typeless format that supports 32 bits per color channel.",
        info: FormatInfo::Linear {
            bits_per_texel: 96,
            bytes_per_texel: 12,
        },
    };

    pub const R32G32B32_FLOAT: DxgiFormat = DxgiFormat {
        name: "R32G32B32_FLOAT",
        value: 6,
        description: "A three-component, 96-bit floating-point format that supports 32 bits per color channel.",
        info: FormatInfo::Linear {
            bits_per_texel: 96,
            bytes_per_texel: 12,
        },
    };

    pub const R32G32B32_UINT: DxgiFormat = DxgiFormat {
        name: "R32G32B32_UINT",
        value: 7,
        description: "A three-component, 96-bit unsigned-integer format that supports 32 bits per color channel.",
        info: FormatInfo::Linear {
            bits_per_texel: 96,
            bytes_per_texel: 12,
        },
    };

    pub const R32G32B32_SINT: DxgiFormat = DxgiFormat {
        name: "R32G32B32_SINT",
        value: 8,
        description: "A three-component, 96-bit signed-integer format that supports 32 bits per color channel.",
        info: FormatInfo::Linear {
            bits_per_texel: 96,
            bytes_per_texel: 12,
        },
    };

    pub const R16G16B16A16_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_TYPELESS",
        value: 9,
        description: "A four-component, 64-bit typeless format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R16G16B16A16_FLOAT: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_FLOAT",
        value: 10,
        description: "A four-component, 64-bit floating-point format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R16G16B16A16_UNORM: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_UNORM",
        value: 11,
        description: "A four-component, 64-bit unsigned-normalized-integer format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R16G16B16A16_UINT: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_UINT",
        value: 12,
        description: "A four-component, 64-bit unsigned-integer format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R16G16B16A16_SNORM: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_SNORM",
        value: 13,
        description: "A four-component, 64-bit signed-normalized-integer format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R16G16B16A16_SINT: DxgiFormat = DxgiFormat {
        name: "R16G16B16A16_SINT",
        value: 14,
        description: "A four-component, 64-bit signed-integer format that supports 16 bits per channel including alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32G32_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32G32_TYPELESS",
        value: 15,
        description: "A two-component, 64-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32G32_FLOAT: DxgiFormat = DxgiFormat {
        name: "R32G32_FLOAT",
        value: 16,
        description: "A two-component, 64-bit floating-point format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32G32_UINT: DxgiFormat = DxgiFormat {
        name: "R32G32_UINT",
        value: 17,
        description: "A two-component, 64-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32G32_SINT: DxgiFormat = DxgiFormat {
        name: "R32G32_SINT",
        value: 18,
        description: "A two-component, 64-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32G8X24_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32G8X24_TYPELESS",
        value: 19,
        description: "A two-component, 64-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const D32_FLOAT_S8X24_UINT: DxgiFormat = DxgiFormat {
        name: "D32_FLOAT_S8X24_UINT",
        value: 20,
        description: "A 32-bit depth, 8-bit stencil format with 24 unused bits.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R32_FLOAT_X8X24_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32_FLOAT_X8X24_TYPELESS",
        value: 21,
        description: "A 32-bit red channel with 8 unused bits and 24 additional unused bits.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const X32_TYPELESS_G8X24_UINT: DxgiFormat = DxgiFormat {
        name: "X32_TYPELESS_G8X24_UINT",
        value: 22,
        description: "A typeless 32-bit component and 8-bit unsigned-integer component with 24 unused bits.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    pub const R10G10B10A2_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R10G10B10A2_TYPELESS",
        value: 23,
        description: "A four-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R10G10B10A2_UNORM: DxgiFormat = DxgiFormat {
        name: "R10G10B10A2_UNORM",
        value: 24,
        description: "A four-component, 32-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R10G10B10A2_UINT: DxgiFormat = DxgiFormat {
        name: "R10G10B10A2_UINT",
        value: 25,
        description: "A four-component, 32-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R11G11B10_FLOAT: DxgiFormat = DxgiFormat {
        name: "R11G11B10_FLOAT",
        value: 26,
        description: "Three partial-precision floating-point numbers encoded into one 32-bit value.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_TYPELESS",
        value: 27,
        description: "A four-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_UNORM: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_UNORM",
        value: 28,
        description: "A four-component, 32-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_UNORM_SRGB",
        value: 29,
        description: "A four-component, 32-bit unsigned-normalized sRGB format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_UINT: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_UINT",
        value: 30,
        description: "A four-component, 32-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_SNORM: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_SNORM",
        value: 31,
        description: "A four-component, 32-bit signed-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8B8A8_SINT: DxgiFormat = DxgiFormat {
        name: "R8G8B8A8_SINT",
        value: 32,
        description: "A four-component, 32-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R16G16_TYPELESS",
        value: 33,
        description: "A two-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_FLOAT: DxgiFormat = DxgiFormat {
        name: "R16G16_FLOAT",
        value: 34,
        description: "A two-component, 32-bit floating-point format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_UNORM: DxgiFormat = DxgiFormat {
        name: "R16G16_UNORM",
        value: 35,
        description: "A two-component, 32-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_UINT: DxgiFormat = DxgiFormat {
        name: "R16G16_UINT",
        value: 36,
        description: "A two-component, 32-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_SNORM: DxgiFormat = DxgiFormat {
        name: "R16G16_SNORM",
        value: 37,
        description: "A two-component, 32-bit signed-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R16G16_SINT: DxgiFormat = DxgiFormat {
        name: "R16G16_SINT",
        value: 38,
        description: "A two-component, 32-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R32_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R32_TYPELESS",
        value: 39,
        description: "A single-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const D32_FLOAT: DxgiFormat = DxgiFormat {
        name: "D32_FLOAT",
        value: 40,
        description: "A single-component, 32-bit floating-point depth format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R32_FLOAT: DxgiFormat = DxgiFormat {
        name: "R32_FLOAT",
        value: 41,
        description: "A single-component, 32-bit floating-point format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R32_UINT: DxgiFormat = DxgiFormat {
        name: "R32_UINT",
        value: 42,
        description: "A single-component, 32-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R32_SINT: DxgiFormat = DxgiFormat {
        name: "R32_SINT",
        value: 43,
        description: "A single-component, 32-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R24G8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R24G8_TYPELESS",
        value: 44,
        description: "A two-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const D24_UNORM_S8_UINT: DxgiFormat = DxgiFormat {
        name: "D24_UNORM_S8_UINT",
        value: 45,
        description: "A 24-bit depth and 8-bit stencil format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R24_UNORM_X8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R24_UNORM_X8_TYPELESS",
        value: 46,
        description: "A 24-bit unsigned-normalized component with 8 additional typeless bits.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const X24_TYPELESS_G8_UINT: DxgiFormat = DxgiFormat {
        name: "X24_TYPELESS_G8_UINT",
        value: 47,
        description: "A 24-bit typeless component with an additional 8-bit unsigned-integer component.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R8G8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R8G8_TYPELESS",
        value: 48,
        description: "A two-component, 16-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R8G8_UNORM: DxgiFormat = DxgiFormat {
        name: "R8G8_UNORM",
        value: 49,
        description: "A two-component, 16-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R8G8_UINT: DxgiFormat = DxgiFormat {
        name: "R8G8_UINT",
        value: 50,
        description: "A two-component, 16-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R8G8_SNORM: DxgiFormat = DxgiFormat {
        name: "R8G8_SNORM",
        value: 51,
        description: "A two-component, 16-bit signed-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R8G8_SINT: DxgiFormat = DxgiFormat {
        name: "R8G8_SINT",
        value: 52,
        description: "A two-component, 16-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R16_TYPELESS",
        value: 53,
        description: "A single-component, 16-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_FLOAT: DxgiFormat = DxgiFormat {
        name: "R16_FLOAT",
        value: 54,
        description: "A single-component, 16-bit floating-point format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const D16_UNORM: DxgiFormat = DxgiFormat {
        name: "D16_UNORM",
        value: 55,
        description: "A single-component, 16-bit unsigned-normalized depth format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_UNORM: DxgiFormat = DxgiFormat {
        name: "R16_UNORM",
        value: 56,
        description: "A single-component, 16-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_UINT: DxgiFormat = DxgiFormat {
        name: "R16_UINT",
        value: 57,
        description: "A single-component, 16-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_SNORM: DxgiFormat = DxgiFormat {
        name: "R16_SNORM",
        value: 58,
        description: "A single-component, 16-bit signed-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R16_SINT: DxgiFormat = DxgiFormat {
        name: "R16_SINT",
        value: 59,
        description: "A single-component, 16-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const R8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "R8_TYPELESS",
        value: 60,
        description: "A single-component, 8-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    pub const R8_UNORM: DxgiFormat = DxgiFormat {
        name: "R8_UNORM",
        value: 61,
        description: "A single-component, 8-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    pub const R8_UINT: DxgiFormat = DxgiFormat {
        name: "R8_UINT",
        value: 62,
        description: "A single-component, 8-bit unsigned-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    pub const R8_SNORM: DxgiFormat = DxgiFormat {
        name: "R8_SNORM",
        value: 63,
        description: "A single-component, 8-bit signed-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    pub const R8_SINT: DxgiFormat = DxgiFormat {
        name: "R8_SINT",
        value: 64,
        description: "A single-component, 8-bit signed-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    pub const A8_UNORM: DxgiFormat = DxgiFormat {
        name: "A8_UNORM",
        value: 65,
        description: "A single-component, 8-bit unsigned-normalized alpha format.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    // Special handling: each byte stores 8 logical texels.
    pub const R1_UNORM: DxgiFormat = DxgiFormat {
        name: "R1_UNORM",
        value: 66,
        description: "A single-component, 1-bit unsigned-normalized integer format.",
        info: FormatInfo::Packed {
            bits_per_texel: 1,
            bytes_per_unit: 1,
            texels_per_unit: 8,
        },
    };

    pub const R9G9B9E5_SHAREDEXP: DxgiFormat = DxgiFormat {
        name: "R9G9B9E5_SHAREDEXP",
        value: 67,
        description: "Three partial-precision floating-point numbers encoded into one 32-bit value.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    // Special handling: packed format, one 32-bit unit contains 2 texels.
    pub const R8G8_B8G8_UNORM: DxgiFormat = DxgiFormat {
        name: "R8G8_B8G8_UNORM",
        value: 68,
        description: "A packed 32-bit format where each unit describes a pair of pixels.",
        info: FormatInfo::Packed {
            bits_per_texel: 16,
            bytes_per_unit: 4,
            texels_per_unit: 2,
        },
    };

    // Special handling: packed format, one 32-bit unit contains 2 texels.
    pub const G8R8_G8B8_UNORM: DxgiFormat = DxgiFormat {
        name: "G8R8_G8B8_UNORM",
        value: 69,
        description: "A packed 32-bit format where each unit describes a pair of pixels.",
        info: FormatInfo::Packed {
            bits_per_texel: 16,
            bytes_per_unit: 4,
            texels_per_unit: 2,
        },
    };

    // BC formats: dimensions are in 4x4 logical texel blocks.
    pub const BC1_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC1_TYPELESS",
        value: 70,
        description: "Four-component typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC1_UNORM: DxgiFormat = DxgiFormat {
        name: "BC1_UNORM",
        value: 71,
        description: "Four-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC1_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "BC1_UNORM_SRGB",
        value: 72,
        description: "Four-component block-compression format for sRGB data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC2_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC2_TYPELESS",
        value: 73,
        description: "Four-component typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC2_UNORM: DxgiFormat = DxgiFormat {
        name: "BC2_UNORM",
        value: 74,
        description: "Four-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC2_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "BC2_UNORM_SRGB",
        value: 75,
        description: "Four-component block-compression format for sRGB data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC3_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC3_TYPELESS",
        value: 76,
        description: "Four-component typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC3_UNORM: DxgiFormat = DxgiFormat {
        name: "BC3_UNORM",
        value: 77,
        description: "Four-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC3_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "BC3_UNORM_SRGB",
        value: 78,
        description: "Four-component block-compression format for sRGB data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC4_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC4_TYPELESS",
        value: 79,
        description: "One-component typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC4_UNORM: DxgiFormat = DxgiFormat {
        name: "BC4_UNORM",
        value: 80,
        description: "One-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC4_SNORM: DxgiFormat = DxgiFormat {
        name: "BC4_SNORM",
        value: 81,
        description: "One-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 8,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC5_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC5_TYPELESS",
        value: 82,
        description: "Two-component typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC5_UNORM: DxgiFormat = DxgiFormat {
        name: "BC5_UNORM",
        value: 83,
        description: "Two-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC5_SNORM: DxgiFormat = DxgiFormat {
        name: "BC5_SNORM",
        value: 84,
        description: "Two-component block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const B5G6R5_UNORM: DxgiFormat = DxgiFormat {
        name: "B5G6R5_UNORM",
        value: 85,
        description: "A 16-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const B5G5R5A1_UNORM: DxgiFormat = DxgiFormat {
        name: "B5G5R5A1_UNORM",
        value: 86,
        description: "A 16-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const B8G8R8A8_UNORM: DxgiFormat = DxgiFormat {
        name: "B8G8R8A8_UNORM",
        value: 87,
        description: "A four-component, 32-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const B8G8R8X8_UNORM: DxgiFormat = DxgiFormat {
        name: "B8G8R8X8_UNORM",
        value: 88,
        description: "A four-component, 32-bit unsigned-normalized-integer format with one unused component.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const R10G10B10_XR_BIAS_A2_UNORM: DxgiFormat = DxgiFormat {
        name: "R10G10B10_XR_BIAS_A2_UNORM",
        value: 89,
        description: "A four-component, 32-bit 2.8-biased fixed-point format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const B8G8R8A8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "B8G8R8A8_TYPELESS",
        value: 90,
        description: "A four-component, 32-bit typeless format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const B8G8R8A8_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "B8G8R8A8_UNORM_SRGB",
        value: 91,
        description: "A four-component, 32-bit unsigned-normalized sRGB format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const B8G8R8X8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "B8G8R8X8_TYPELESS",
        value: 92,
        description: "A four-component, 32-bit typeless format with one unused component.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const B8G8R8X8_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "B8G8R8X8_UNORM_SRGB",
        value: 93,
        description: "A four-component, 32-bit unsigned-normalized sRGB format with one unused component.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const BC6H_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC6H_TYPELESS",
        value: 94,
        description: "A typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC6H_UF16: DxgiFormat = DxgiFormat {
        name: "BC6H_UF16",
        value: 95,
        description: "A block-compression format using unsigned floating-point data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC6H_SF16: DxgiFormat = DxgiFormat {
        name: "BC6H_SF16",
        value: 96,
        description: "A block-compression format using signed floating-point data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC7_TYPELESS: DxgiFormat = DxgiFormat {
        name: "BC7_TYPELESS",
        value: 97,
        description: "A typeless block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC7_UNORM: DxgiFormat = DxgiFormat {
        name: "BC7_UNORM",
        value: 98,
        description: "A block-compression format.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const BC7_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "BC7_UNORM_SRGB",
        value: 99,
        description: "A block-compression format for sRGB data.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const AYUV: DxgiFormat = DxgiFormat {
        name: "AYUV",
        value: 100,
        description: "Most common YUV 4:4:4 video resource format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const Y410: DxgiFormat = DxgiFormat {
        name: "Y410",
        value: 101,
        description: "10-bit per channel packed YUV 4:4:4 video resource format.",
        info: FormatInfo::Linear {
            bits_per_texel: 32,
            bytes_per_texel: 4,
        },
    };

    pub const Y416: DxgiFormat = DxgiFormat {
        name: "Y416",
        value: 102,
        description: "16-bit per channel packed YUV 4:4:4 video resource format.",
        info: FormatInfo::Linear {
            bits_per_texel: 64,
            bytes_per_texel: 8,
        },
    };

    // Special handling: planar YUV 4:2:0 layout.
    pub const NV12: DxgiFormat = DxgiFormat {
        name: "NV12",
        value: 103,
        description: "Most common YUV 4:2:0 video resource format.",
        info: FormatInfo::Planar,
    };

    // Special handling: planar YUV 4:2:0 layout.
    pub const P010: DxgiFormat = DxgiFormat {
        name: "P010",
        value: 104,
        description: "10-bit per channel planar YUV 4:2:0 video resource format.",
        info: FormatInfo::Planar,
    };

    // Special handling: planar YUV 4:2:0 layout.
    pub const P016: DxgiFormat = DxgiFormat {
        name: "P016",
        value: 105,
        description: "16-bit per channel planar YUV 4:2:0 video resource format.",
        info: FormatInfo::Planar,
    };

    // Special handling: implementation-defined planar YUV 4:2:0 layout.
    pub const FORMAT_420_OPAQUE: DxgiFormat = DxgiFormat {
        name: "420_OPAQUE",
        value: 106,
        description: "8-bit per channel planar YUV 4:2:0 video resource format with an opaque implementation-defined layout.",
        info: FormatInfo::Planar,
    };

    // Special handling: packed YUV 4:2:2, 2 texels per storage unit.
    pub const YUY2: DxgiFormat = DxgiFormat {
        name: "YUY2",
        value: 107,
        description: "Most common YUV 4:2:2 video resource format.",
        info: FormatInfo::Packed {
            bits_per_texel: 16,
            bytes_per_unit: 4,
            texels_per_unit: 2,
        },
    };

    // Special handling: packed YUV 4:2:2, 2 texels per storage unit.
    pub const Y210: DxgiFormat = DxgiFormat {
        name: "Y210",
        value: 108,
        description: "10-bit per channel packed YUV 4:2:2 video resource format.",
        info: FormatInfo::Packed {
            bits_per_texel: 32,
            bytes_per_unit: 8,
            texels_per_unit: 2,
        },
    };

    // Special handling: packed YUV 4:2:2, 2 texels per storage unit.
    pub const Y216: DxgiFormat = DxgiFormat {
        name: "Y216",
        value: 109,
        description: "16-bit per channel packed YUV 4:2:2 video resource format.",
        info: FormatInfo::Packed {
            bits_per_texel: 32,
            bytes_per_unit: 8,
            texels_per_unit: 2,
        },
    };

    // Special handling: planar YUV 4:1:1 layout.
    pub const NV11: DxgiFormat = DxgiFormat {
        name: "NV11",
        value: 110,
        description: "Most common planar YUV 4:1:1 video resource format.",
        info: FormatInfo::Planar,
    };

    // Special handling may be required for palette interpretation.
    pub const AI44: DxgiFormat = DxgiFormat {
        name: "AI44",
        value: 111,
        description: "4-bit palletized YUV format commonly used for DVD subpicture.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    // Special handling may be required for palette interpretation.
    pub const IA44: DxgiFormat = DxgiFormat {
        name: "IA44",
        value: 112,
        description: "4-bit palletized YUV format commonly used for DVD subpicture.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    // Special handling may be required for palette interpretation.
    pub const P8: DxgiFormat = DxgiFormat {
        name: "P8",
        value: 113,
        description: "8-bit palletized format used for palletized RGB and YUV data.",
        info: FormatInfo::Linear {
            bits_per_texel: 8,
            bytes_per_texel: 1,
        },
    };

    // Special handling may be required for palette interpretation.
    pub const A8P8: DxgiFormat = DxgiFormat {
        name: "A8P8",
        value: 114,
        description: "8-bit palletized format with 8 bits of alpha.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };

    pub const B4G4R4A4_UNORM: DxgiFormat = DxgiFormat {
        name: "B4G4R4A4_UNORM",
        value: 115,
        description: "A four-component, 16-bit unsigned-normalized-integer format.",
        info: FormatInfo::Linear {
            bits_per_texel: 16,
            bytes_per_texel: 2,
        },
    };


    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-
    //NVIDIA ATSC extended enums for switch. These aren't valid
    //DXGI formats for DDS, so are not included in `DXGI_FORMATS`
    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-


    pub const ASTC_4X4_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_4X4_TYPELESS",
        value: 133,
        description: "A 4x4 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const ASTC_4X4_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_4X4_UNORM",
        value: 134,
        description: "A 4x4 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const ASTC_4X4_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_4X4_UNORM_SRGB",
        value: 135,
        description: "A 4x4 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 8,
            bytes_per_block: 16,
            block_width: 4,
            block_height: 4,
        },
    };

    pub const ASTC_5X4_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_5X4_TYPELESS",
        value: 137,
        description: "A 5x4 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 6,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 4,
        },
    };

    pub const ASTC_5X4_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_5X4_UNORM",
        value: 138,
        description: "A 5x4 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 6,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 4,
        },
    };

    pub const ASTC_5X4_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_5X4_UNORM_SRGB",
        value: 139,
        description: "A 5x4 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 6,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 4,
        },
    };

    pub const ASTC_5X5_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_5X5_TYPELESS",
        value: 141,
        description: "A 5x5 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 5,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 5,
        },
    };

    pub const ASTC_5X5_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_5X5_UNORM",
        value: 142,
        description: "A 5x5 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 5,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 5,
        },
    };

    pub const ASTC_5X5_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_5X5_UNORM_SRGB",
        value: 143,
        description: "A 5x5 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 5,
            bytes_per_block: 16,
            block_width: 5,
            block_height: 5,
        },
    };

    pub const ASTC_6X5_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_6X5_TYPELESS",
        value: 145,
        description: "A 6x5 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 5,
        },
    };

    pub const ASTC_6X5_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_6X5_UNORM",
        value: 146,
        description: "A 6x5 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 5,
        },
    };

    pub const ASTC_6X5_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_6X5_UNORM_SRGB",
        value: 147,
        description: "A 6x5 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 4,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 5,
        },
    };

    pub const ASTC_6X6_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_6X6_TYPELESS",
        value: 149,
        description: "A 6x6 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 6,
        },
    };

    pub const ASTC_6X6_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_6X6_UNORM",
        value: 150,
        description: "A 6x6 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 6,
        },
    };

    pub const ASTC_6X6_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_6X6_UNORM_SRGB",
        value: 151,
        description: "A 6x6 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 6,
            block_height: 6,
        },
    };

    pub const ASTC_8X5_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_8X5_TYPELESS",
        value: 153,
        description: "An 8x5 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 5,
        },
    };

    pub const ASTC_8X5_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_8X5_UNORM",
        value: 154,
        description: "An 8x5 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 5,
        },
    };

    pub const ASTC_8X5_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_8X5_UNORM_SRGB",
        value: 155,
        description: "An 8x5 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 3,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 5,
        },
    };

    pub const ASTC_8X6_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_8X6_TYPELESS",
        value: 157,
        description: "An 8x6 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 6,
        },
    };

    pub const ASTC_8X6_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_8X6_UNORM",
        value: 158,
        description: "An 8x6 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 6,
        },
    };

    pub const ASTC_8X6_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_8X6_UNORM_SRGB",
        value: 159,
        description: "An 8x6 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 6,
        },
    };

    pub const ASTC_8X8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_8X8_TYPELESS",
        value: 161,
        description: "An 8x8 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 8,
        },
    };

    pub const ASTC_8X8_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_8X8_UNORM",
        value: 162,
        description: "An 8x8 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 8,
        },
    };

    pub const ASTC_8X8_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_8X8_UNORM_SRGB",
        value: 163,
        description: "An 8x8 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 8,
            block_height: 8,
        },
    };

    pub const ASTC_10X5_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_10X5_TYPELESS",
        value: 165,
        description: "A 10x5 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 5,
        },
    };

    pub const ASTC_10X5_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_10X5_UNORM",
        value: 166,
        description: "A 10x5 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 5,
        },
    };

    pub const ASTC_10X5_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_10X5_UNORM_SRGB",
        value: 167,
        description: "A 10x5 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 5,
        },
    };

    pub const ASTC_10X6_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_10X6_TYPELESS",
        value: 169,
        description: "A 10x6 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 6,
        },
    };

    pub const ASTC_10X6_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_10X6_UNORM",
        value: 170,
        description: "A 10x6 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 6,
        },
    };

    pub const ASTC_10X6_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_10X6_UNORM_SRGB",
        value: 171,
        description: "A 10x6 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 2,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 6,
        },
    };

    pub const ASTC_10X8_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_10X8_TYPELESS",
        value: 173,
        description: "A 10x8 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 8,
        },
    };

    pub const ASTC_10X8_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_10X8_UNORM",
        value: 174,
        description: "A 10x8 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 8,
        },
    };

    pub const ASTC_10X8_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_10X8_UNORM_SRGB",
        value: 175,
        description: "A 10x8 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 8,
        },
    };

    pub const ASTC_10X10_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_10X10_TYPELESS",
        value: 177,
        description: "A 10x10 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 10,
        },
    };

    pub const ASTC_10X10_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_10X10_UNORM",
        value: 178,
        description: "A 10x10 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 10,
        },
    };

    pub const ASTC_10X10_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_10X10_UNORM_SRGB",
        value: 179,
        description: "A 10x10 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 10,
            block_height: 10,
        },
    };

    pub const ASTC_12X10_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_12X10_TYPELESS",
        value: 181,
        description: "A 12x10 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 10,
        },
    };

    pub const ASTC_12X10_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_12X10_UNORM",
        value: 182,
        description: "A 12x10 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 10,
        },
    };

    pub const ASTC_12X10_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_12X10_UNORM_SRGB",
        value: 183,
        description: "A 12x10 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 1,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 10,
        },
    };

    pub const ASTC_12X12_TYPELESS: DxgiFormat = DxgiFormat {
        name: "ASTC_12X12_TYPELESS",
        value: 185,
        description: "A 12x12 block-compressed typeless format using 128 bits per block.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 0,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 12,
        },
    };

    pub const ASTC_12X12_UNORM: DxgiFormat = DxgiFormat {
        name: "ASTC_12X12_UNORM",
        value: 186,
        description: "A 12x12 block-compressed format with unsigned normalized color components.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 0,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 12,
        },
    };

    pub const ASTC_12X12_UNORM_SRGB: DxgiFormat = DxgiFormat {
        name: "ASTC_12X12_UNORM_SRGB",
        value: 187,
        description: "A 12x12 block-compressed format with unsigned normalized color components in sRGB color space.",
        info: FormatInfo::BlockCompressed {
            bits_per_texel: 0,
            bytes_per_block: 16,
            block_width: 12,
            block_height: 12,
        },
    };

    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-
    // Type def end
    //-.-..-.-.-.-.-.-.-.-.-.--.-.-.-.-.-.-.-.-..--.-.-.-.-.-.-.-.-.-.-.-

    pub const DXGI_FORMATS: &[DxgiFormat] = &[
        Self::UNKNOWN,
        Self::R32G32B32A32_TYPELESS,
        Self::R32G32B32A32_FLOAT,
        Self::R32G32B32A32_UINT,
        Self::R32G32B32A32_SINT,
        Self::R32G32B32_TYPELESS,
        Self::R32G32B32_FLOAT,
        Self::R32G32B32_UINT,
        Self::R32G32B32_SINT,
        Self::R16G16B16A16_TYPELESS,
        Self::R16G16B16A16_FLOAT,
        Self::R16G16B16A16_UNORM,
        Self::R16G16B16A16_UINT,
        Self::R16G16B16A16_SNORM,
        Self::R16G16B16A16_SINT,
        Self::R32G32_TYPELESS,
        Self::R32G32_FLOAT,
        Self::R32G32_UINT,
        Self::R32G32_SINT,
        Self::R32G8X24_TYPELESS,
        Self::D32_FLOAT_S8X24_UINT,
        Self::R32_FLOAT_X8X24_TYPELESS,
        Self::X32_TYPELESS_G8X24_UINT,
        Self::R10G10B10A2_TYPELESS,
        Self::R10G10B10A2_UNORM,
        Self::R10G10B10A2_UINT,
        Self::R11G11B10_FLOAT,
        Self::R8G8B8A8_TYPELESS,
        Self::R8G8B8A8_UNORM,
        Self::R8G8B8A8_UNORM_SRGB,
        Self::R8G8B8A8_UINT,
        Self::R8G8B8A8_SNORM,
        Self::R8G8B8A8_SINT,
        Self::R16G16_TYPELESS,
        Self::R16G16_FLOAT,
        Self::R16G16_UNORM,
        Self::R16G16_UINT,
        Self::R16G16_SNORM,
        Self::R16G16_SINT,
        Self::R32_TYPELESS,
        Self::D32_FLOAT,
        Self::R32_FLOAT,
        Self::R32_UINT,
        Self::R32_SINT,
        Self::R24G8_TYPELESS,
        Self::D24_UNORM_S8_UINT,
        Self::R24_UNORM_X8_TYPELESS,
        Self::X24_TYPELESS_G8_UINT,
        Self::R8G8_TYPELESS,
        Self::R8G8_UNORM,
        Self::R8G8_UINT,
        Self::R8G8_SNORM,
        Self::R8G8_SINT,
        Self::R16_TYPELESS,
        Self::R16_FLOAT,
        Self::D16_UNORM,
        Self::R16_UNORM,
        Self::R16_UINT,
        Self::R16_SNORM,
        Self::R16_SINT,
        Self::R8_TYPELESS,
        Self::R8_UNORM,
        Self::R8_UINT,
        Self::R8_SNORM,
        Self::R8_SINT,
        Self::A8_UNORM,
        Self::R1_UNORM,
        Self::R9G9B9E5_SHAREDEXP,
        Self::R8G8_B8G8_UNORM,
        Self::G8R8_G8B8_UNORM,
        Self::BC1_TYPELESS,
        Self::BC1_UNORM,
        Self::BC1_UNORM_SRGB,
        Self::BC2_TYPELESS,
        Self::BC2_UNORM,
        Self::BC2_UNORM_SRGB,
        Self::BC3_TYPELESS,
        Self::BC3_UNORM,
        Self::BC3_UNORM_SRGB,
        Self::BC4_TYPELESS,
        Self::BC4_UNORM,
        Self::BC4_SNORM,
        Self::BC5_TYPELESS,
        Self::BC5_UNORM,
        Self::BC5_SNORM,
        Self::B5G6R5_UNORM,
        Self::B5G5R5A1_UNORM,
        Self::B8G8R8A8_UNORM,
        Self::B8G8R8X8_UNORM,
        Self::R10G10B10_XR_BIAS_A2_UNORM,
        Self::B8G8R8A8_TYPELESS,
        Self::B8G8R8A8_UNORM_SRGB,
        Self::B8G8R8X8_TYPELESS,
        Self::B8G8R8X8_UNORM_SRGB,
        Self::BC6H_TYPELESS,
        Self::BC6H_UF16,
        Self::BC6H_SF16,
        Self::BC7_TYPELESS,
        Self::BC7_UNORM,
        Self::BC7_UNORM_SRGB,
        Self::AYUV,
        Self::Y410,
        Self::Y416,
        Self::NV12,
        Self::P010,
        Self::P016,
        Self::FORMAT_420_OPAQUE,
        Self::YUY2,
        Self::Y210,
        Self::Y216,
        Self::NV11,
        Self::AI44,
        Self::IA44,
        Self::P8,
        Self::A8P8,
        Self::B4G4R4A4_UNORM,
    ];


    pub fn name(&self) -> &str {
        self.name
    }

    pub fn id(&self) -> u8 {
        self.value
    }

    pub fn info(&self) -> FormatInfo {
        self.info
    }
    
    pub fn describe(&self) -> &str {
        self.description
    }

    pub fn from_id(id: u8) -> Result<DxgiFormat, FerrisoulsError> {
        for format in Self::DXGI_FORMATS.iter() {
            if id == format.id() {
                return Ok(format.clone());
            }
        }
        Err(FormatNotFound)
    }

    pub fn from_name(name: &str) -> Result<DxgiFormat, FerrisoulsError> {
        for format in Self::DXGI_FORMATS.iter() {
            if name == format.name {
                return Ok(format.clone());
            }
        }
        Err(FormatNotFound)
    }

    //TPFTexture stuff

    /// Get dxgi format from internal enum value found in TPFTexture object
    pub fn from_internal(id: u8) -> DxgiFormat {
        match id {
            0 | 1 | 25 | 29 | 108 | 109 => Self::BC1_UNORM,
            3 => Self::BC2_UNORM,
            5 | 23 | 33 | 110 => Self::BC3_UNORM,
            6 => Self::B5G5R5A1_UNORM,
            //10 is A8G8B8R8 on PS3
            8 | 10 | 105 => Self::R8G8B8A8_UNORM,
            9 => Self::B8G8R8A8_UNORM,
            //16 - A8 swizzled on PS3
            //26 - 8-bit pallette indices per pixel, swizzled on PS3
            16 | 26 => Self::A8_UNORM,
            22 => Self::R16G16B16A16_UNORM,
            24 | 103 => Self::BC4_UNORM,
            36 | 104 => Self::BC5_UNORM,
            //37 - BC6 HDR, not in SoulsFormats for some reason?
            37 | 100 | 113 | 115 => Self::BC6H_UF16,
            //38 - linear BC7, not in SoulsFormats for some reason?
            38 | 102 | 106 | 107 => Self::BC7_UNORM,
            112 => Self::BC7_UNORM_SRGB,

            //SFNext note:
            //Duskbloods (Switch 2) ASTC formats. The TPF's DXGI metadata field is
            //used for these when present; these entries are a fallback only.
            0xCF => Self::ASTC_8X8_UNORM,

            _=> Self::UNKNOWN
        }
    }

    /// Get internal enum value used by fromsoft for TPFs
    pub fn to_internal(&self) -> Result<u8, FerrisoulsError> {
        Ok(match *self {
            Self::BC1_UNORM => 0,
            Self::BC2_UNORM => 3,
            Self::BC3_UNORM => 5,
            Self::B5G5R5A1_UNORM => 6,
            Self::R8G8B8A8_UNORM => 8,
            Self::B8G8R8A8_UNORM => 9,
            Self::A8_UNORM => 16,
            Self::R16G16B16A16_UNORM => 22,
            Self::BC4_UNORM => 24,
            Self::BC5_UNORM => 104,
            Self::BC6H_UF16 => 100,
            Self::BC7_UNORM => 102,
            Self::BC7_UNORM_SRGB => 112,
            _ => { return Err(FormatNotFound); }
        })
    }

    /// Get four-cc from internal enum value.
    pub fn fourcc(id: u8) -> Option<&'static str> {
        Some(match id {
            0 | 1 | 25 | 29 | 108 | 109 => "DXT1",
            3 => "DXT3",
            5 | 23 | 33 | 110 => "DXT5",
            //SFNext note:
            // 0x71 = D3DFMT_A16B16G16R16F; legacy fallback only — RGBA16 DXGI fields now get a DX10 header via DX10DXGI
            22 => "q\0\0\0",  
            24 | 103 => "ATI1",
            104 => "ATI2",
            _ => return None,
        })
    }

    ///Returns DxgiFormat from four-cc
    pub fn from_fourcc(fourcc: &str) -> Option<DxgiFormat> {
        Some(match fourcc {
            "DXT1" | "DXT2" => DxgiFormat::BC1_UNORM,
            "DXT3" => DxgiFormat::BC2_UNORM,
            "DXT4" | "DXT5" => DxgiFormat::BC3_UNORM,
            "ATI1" => DxgiFormat::BC4_UNORM,
            "BC4S" => DxgiFormat::BC4_SNORM,
            "ATI2" | "BC5U" => DxgiFormat::BC5_UNORM,
            "BC5S" => DxgiFormat::BC5_SNORM,
            "RGBG" => DxgiFormat::R8G8_B8G8_UNORM,
            "GRGB" => DxgiFormat::G8R8_G8B8_UNORM,
            "$\0\0\0" => DxgiFormat::R16G16B16A16_UNORM, // 36
            "n\0\0\0" => DxgiFormat::R16G16B16A16_SNORM,   // 110
            "o\0\0\0" => DxgiFormat::R16_FLOAT,            // 111
            "p\0\0\0" => DxgiFormat::R16G16_FLOAT,         // 112
            "q\0\0\0" => DxgiFormat::R16G16B16A16_FLOAT,   // 113
            "r\0\0\0" => DxgiFormat::R32_FLOAT,            // 114
            "s\0\0\0" => DxgiFormat::R32G32_FLOAT,          // 115
            "t\0\0\0" => DxgiFormat::R32G32B32A32_FLOAT,   // 116
            _ => { return None; }
        })
    }

    /// Returns true if given format needs a DX10 header
    pub fn needs_dx10(id: u8) -> bool {
        matches!(
            id,
            29 | 65 | 72 | 75 | 78 | 86 | 91 | 93 | 94 | 95 | 96 | 97 | 98 | 99
            // SFNext adds these for Duskbloods ?
            | 10 | 11 | 12 | 13 | 14
        )
    }

    ///Returns self bits per block. This info is available in `self.info()` but it can be useful to check quickly.
    pub fn compressed_bpb(id: u8) -> Option<u8> {
        match id {
            0 | 1 | 24 | 25 | 29 | 103 | 108 | 109 => Some(8),
            3 | 5 | 23 | 33 | 36 | 100 | 102 | 103 | 104 | 106 | 107 | 110 | 112 | 113 | 115 => Some(16),
            _=> None
        }   
    }

    ///Returns self bytes per pixel. This info is available in `self.info()` but it can be useful to check quickly.
    pub fn uncompressed_bpp(id: u8) -> Option<u8> {
        match id {
            16 | 26 => Some(1),
            6 => Some(2),
            22 => Some(8),
            8 | 9 | 10 | 105 => Some(4),
            _=> None
        }
    }


    // ---------------------------------------------------------------------------
    // ASTC stuff.
    // ---------------------------------------------------------------------------


    ///NVIDIA's extended ASTC formats. They aren't valid DXGI formats for DDS so they aren't in
    /// `DXGI_FORMATS`. Ordered the same as the Vulkan ASTC formats.
    pub const ASTC_FORMATS: &[DxgiFormat] = &[
        Self::ASTC_4X4_TYPELESS,
        Self::ASTC_4X4_UNORM,
        Self::ASTC_4X4_UNORM_SRGB,
        Self::ASTC_5X4_TYPELESS,
        Self::ASTC_5X4_UNORM,
        Self::ASTC_5X4_UNORM_SRGB,
        Self::ASTC_5X5_TYPELESS,
        Self::ASTC_5X5_UNORM,
        Self::ASTC_5X5_UNORM_SRGB,
        Self::ASTC_6X5_TYPELESS,
        Self::ASTC_6X5_UNORM,
        Self::ASTC_6X5_UNORM_SRGB,
        Self::ASTC_6X6_TYPELESS,
        Self::ASTC_6X6_UNORM,
        Self::ASTC_6X6_UNORM_SRGB,
        Self::ASTC_8X5_TYPELESS,
        Self::ASTC_8X5_UNORM,
        Self::ASTC_8X5_UNORM_SRGB,
        Self::ASTC_8X6_TYPELESS,
        Self::ASTC_8X6_UNORM,
        Self::ASTC_8X6_UNORM_SRGB,
        Self::ASTC_8X8_TYPELESS,
        Self::ASTC_8X8_UNORM,
        Self::ASTC_8X8_UNORM_SRGB,
        Self::ASTC_10X5_TYPELESS,
        Self::ASTC_10X5_UNORM,
        Self::ASTC_10X5_UNORM_SRGB,
        Self::ASTC_10X6_TYPELESS,
        Self::ASTC_10X6_UNORM,
        Self::ASTC_10X6_UNORM_SRGB,
        Self::ASTC_10X8_TYPELESS,
        Self::ASTC_10X8_UNORM,
        Self::ASTC_10X8_UNORM_SRGB,
        Self::ASTC_10X10_TYPELESS,
        Self::ASTC_10X10_UNORM,
        Self::ASTC_10X10_UNORM_SRGB,
        Self::ASTC_12X10_TYPELESS,
        Self::ASTC_12X10_UNORM,
        Self::ASTC_12X10_UNORM_SRGB,
        Self::ASTC_12X12_TYPELESS,
        Self::ASTC_12X12_UNORM,
        Self::ASTC_12X12_UNORM_SRGB,
    ];

    /// Like `from_id`, but also finds the extended ASTC ids. Use this for TPF / KTX2 metadata.
    pub fn from_id_extended(id: u8) -> Result<DxgiFormat, FerrisoulsError> {
        Self::from_id(id).or_else(|_| {
            Self::ASTC_FORMATS
                .iter()
                .find(|f| f.value == id)
                .copied()
                .ok_or(FormatNotFound)
        })
    }

    fn astc_index(&self) -> Option<usize> {
        Self::ASTC_FORMATS.iter().position(|f| f.value == self.value)
    }

    /// True for any of the extended ASTC formats.
    pub fn is_astc(&self) -> bool {
        self.astc_index().is_some()
    }

    /// True for the sRGB ASTC formats.
    pub fn is_astc_srgb(&self) -> bool {
        self.astc_index().is_some_and(|i| i % 3 == 2)
    }

    /// The Vulkan / KTX2 `VkFormat` for an ASTC UNORM or SRGB format. `None` for typeless and non ASTC formats.
    pub fn to_vulkan(&self) -> Option<u32> {
        let index = self.astc_index()?;
        let srgb = match index % 3 {
            1 => 0,
            2 => 1,
            _ => return None,
        };
        //157 is `VK_FORMAT_ASTC_4x4_UNORM_BLOCK`. The Vulkan ASTC formats follow it in (UNORM, SRGB) pairs per footprint.
        Some(157 + (index / 3) as u32 * 2 + srgb)
    }

    /// The ASTC format for a standard Vulkan ASTC `VkFormat`.
    pub fn from_vulkan(vk_format: u32) -> Option<DxgiFormat> {
        //157 is `VK_FORMAT_ASTC_4x4_UNORM_BLOCK`. The Vulkan ASTC formats follow it in (UNORM, SRGB) pairs per footprint.
        let index = vk_format.checked_sub(157)? as usize;
        Self::ASTC_FORMATS.get((index >> 1) * 3 + 1 + (index & 1)).copied()
    }

    /// The ASTC UNORM or SRGB format with the given block footprint.
    pub fn astc_from_footprint(block_width: u8, block_height: u8, srgb: bool) -> Option<DxgiFormat> {
        Self::ASTC_FORMATS
            .iter()
            .skip(1 + srgb as usize)
            .step_by(3)
            .find(|f| f.info.block_dimensions() == (block_width, block_height))
            .copied()
    }
}

impl Default for DxgiFormat {
    fn default() -> Self {
        Self::UNKNOWN
    }
}

impl std::fmt::Display for DxgiFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_get_works() -> Result<(), FerrisoulsError> {
        let format = DxgiFormat::from_id(71)?;
        assert_eq!(format, DxgiFormat::BC1_UNORM);
        return Ok(());
    }

    #[test]
    fn test_from_tpftexture_and_properties() -> Result<(), FerrisoulsError> {
        let format = DxgiFormat::from_internal(106);
        assert_eq!(format.id(), 98);
        assert_eq!(format.name(), "BC7_UNORM");
        assert_eq!(format.info(), FormatInfo::BlockCompressed { bits_per_texel: 8, bytes_per_block: 16, block_width: 4, block_height: 4 });
        return Ok(());
    }

    #[test]
    fn e() {
        for i in 0..120 {
            let r = DxgiFormat::from_internal(i);
            match r {
                DxgiFormat::UNKNOWN => {continue;},
                d  => println!("{} => {}", i, d.id()),
            }
        }
    }

    #[test]
    fn vulkan_mapping_roundtrips() {
        let mut count = 0;
        for f in DxgiFormat::ASTC_FORMATS {
            match f.to_vulkan() {
                Some(vk) => {
                    assert_eq!(DxgiFormat::from_vulkan(vk), Some(*f), "{}", f.name());
                    let (w, h) = f.info().block_dimensions();
                    assert_eq!(DxgiFormat::astc_from_footprint(w, h, f.is_astc_srgb()), Some(*f));
                    count += 1;
                }
                None => assert!(f.name().ends_with("TYPELESS")),
            }
        }
        assert_eq!(count, 28);

        assert_eq!(DxgiFormat::ASTC_4X4_UNORM.to_vulkan(), Some(157));
        assert_eq!(DxgiFormat::ASTC_12X12_UNORM_SRGB.to_vulkan(), Some(184));
        assert_eq!(DxgiFormat::from_vulkan(156), None);
        assert_eq!(DxgiFormat::from_vulkan(185), None);
        assert_eq!(DxgiFormat::BC7_UNORM.to_vulkan(), None);
    }
}

