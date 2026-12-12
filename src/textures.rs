//! This module contains some submodules for handling anything to do with textures,
//! as well as some example functions for their uses in 'the field'.

use std::{io::Write, path::Path};

use crate::errors::FerrisoulsError;


pub mod dxgi;
pub mod dds;
pub mod utils;
pub mod swizzling;
pub mod headerizer;
pub mod image;
pub mod ktx2;



///Dumps all icons in the binder by cropping them according to dimensions defined in the shoebox layout.
/// 
/// ## Note:
/// 
///As these DDS files are block-compressed, their dimensions must all be multiples of 4.
/// 
///Therefore, this code rounds all subtexture dimensions so that they are valid. Some of these icons will not look
/// identical to how they are in game, especially if they are small. If you want them to be cropped correctly,
/// handle the raw bytes from `TPFTexture::to_dds::to_bytes` yourself with custom conversion and editing logic.
/// 
///Alternatively, call `TPFTexture::to_png` and then manipulate the raw bytes in place with a library of your choice.
/// 
///Item icons are generally aligned to 4x4 so if you're dumping specifically for those (as you're likely to), they should look fine.
/// 
/// ## Safety:
/// 
///This function loads BND4s, which are likely in KRAK format and thus need oo2core loaded. Safety cannot be guaranteed for 
/// an external library.
pub unsafe fn dump_icons_dds(tpf_path: &Path, sblyt_path: &Path, output_dir: &Path) -> Result<(), crate::errors::FerrisoulsError> {
    use crate::{binary::IO, binders::Binder};
    use crate::formats::{tpf::TPF, sblyt::{Layout, LayoutBinder}};
    use crate::textures::dds::DDS;

    //try to automatically find and load oo2core
    unsafe { crate::oodle::auto_oodle().unwrap(); }

    //create output location if it doesn't xist
    std::fs::create_dir_all(output_dir)?;

    //Decompress and unpack binders
    let (mut sblyt, _) = unsafe { LayoutBinder::read(sblyt_path)? };
    let (tpf, _) = unsafe { TPF::read(tpf_path)? };

    for tex in tpf.iter() {
        let mut dds = tex.to_dds()?;

        //find a layout matching the texture name. use l.stem because e.g:
        //tex.name = SB_Boss
        //l.name = N:\\NTC\\data\\Menu\\ScaleForm\\SBLayout\\01_Common\\hi\\SB_Boss.layout
        let layout: Option<&mut Layout> = sblyt
            .iter_mut()
            .find(|l| l.stem() == tex.name);

        match layout {
            None => {
                //no layout was found, write standard texture 
                dds.to_file(&output_dir.join(format!("{}.dds", tex.name)))?
            },

            Some(mut layout) => {
                //layout was found, create a new folder with the same name as the atlas
                let texture_dir = output_dir.join(&tex.name);
                std::fs::create_dir_all(&texture_dir)?;

                //write each icon by cropping it from the parent texture
                for sub in layout.iter() {
                    //round all attribute to the nearest value divisble by 4
                    //we do this because BC formats are 4x4 texels
                    let sub = &sub.round_to(4);
                    //some textures like menu lines have 0 height and can't be divided by 4
                    if !(sub.width > 0 && sub.height > 0) {
                        eprintln!("Skipping file with invalid dimensions:\n{:?}", sub);
                        continue;
                    }

                    //create new dds using cropped bytes from the original
                    let mut icon = dds.crop(sub.x, sub.y, sub.width, sub.height)?;
                    let file_name = format!("{}.dds", sub.name.replace(".png", ""));
                    //write dds file to the parent folder
                    icon.to_file(&texture_dir.join(file_name))?;
                }
            }
        }
    }
    Ok(())
}


///Exports all Atlases in a given TPF to the output directory as `.dds` files.
/// 
/// ## Safety:
/// 
///This function loads BND4s, which are likely in KRAK format and thus need oo2core loaded. Safety cannot be guaranteed for 
/// an external library.
pub unsafe fn dump_atlases(tpf_path: &Path, output_dir: &Path) -> Result<(), crate::errors::FerrisoulsError> {
    use crate::{binary::IO, binders::Binder};
    use crate::formats::tpf::TPF;
    use crate::textures::image::ImageFormat;

    unsafe { crate::oodle::auto_oodle().unwrap(); }

    std::fs::create_dir_all(output_dir)?;
    let (tpf, _) = unsafe { TPF::read(tpf_path)? };

    for tex in tpf.iter() {
        let file_path = &output_dir.join(tex.name.clone())
            .with_extension("dds");

        tex.to_dds()?
            .to_file(file_path)?;
    }
    Ok(())
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "intensive"]
    fn test_dumper() {
        unsafe {
            dump_atlases(
                &Path::new("tests/common.tpf.dcx"),
                &Path::new(r"C:\Users\lstr\Downloads\Textures")
            ).unwrap()
        }
    }

    #[test]
    #[ignore = "intensive"]
    fn test_icon_dumper() {
        unsafe {
            dump_icons_dds(
                &Path::new("tests/01_common.tpf.dcx"),
                &Path::new("tests/01_common.sblytbnd.dcx"),
                &Path::new(r"C:\Users\lstr\Downloads\Textures")
            ).unwrap()
        }
    }
}
