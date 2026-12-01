//! The published server is part of this component, not an npm installer.
use pitwall_extension::files::{self,Root};
use sha2::{Digest,Sha256};
include!("bundled_server_files.rs");
pub const VERSION:&str="0.9.0";
pub const PREFIX:&str="server/agention-0.9.0";
pub const ENTRY:&str="{data}/files/server/agention-0.9.0/dist/agention.js";
/// Bounded digest work per event; largest member is below the SDK's 8 MiB cap.
/// Only immutable versioned distribution members are written, never the DB.
#[derive(Default)]
pub struct Preparation { member:usize, offset:usize, digest:Sha256 }
impl Preparation {
    pub fn step(&mut self)->Result<bool,String>{
        let Some((name,bytes,expected))=FILES.get(self.member) else{return Ok(true)};
        let path=format!("{PREFIX}/{name}");
        if self.offset==0 && files::read(&Root::Data,&path).is_ok_and(|old|old.as_slice()==*bytes){self.member+=1;return Ok(self.member==FILES.len());}
        let end=(self.offset+256*1024).min(bytes.len());
        self.digest.update(&bytes[self.offset..end]);self.offset=end;
        if end==bytes.len(){
            let actual=std::mem::take(&mut self.digest).finalize();
            if format!("{actual:x}")!=*expected{return Err("The included server failed its integrity check.".into());}
            files::write(&Root::Data,&path,bytes).map_err(|_|"Could not prepare the included server in its private folder. Check storage space.".to_string())?;
            self.member+=1;self.offset=0;
        }
        Ok(self.member==FILES.len())
    }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn pinned_distribution_fits_public_sdk_limits_and_keeps_licenses(){assert_eq!(FILES.len(),19);assert_eq!(FILES.iter().map(|(_,bytes,_)|bytes.len()).sum::<usize>(),10308934);assert!(FILES.iter().all(|(_,bytes,_)|bytes.len()<=8*1024*1024));assert!(FILES.iter().any(|(name,_,_)|*name=="LICENSE"));assert!(FILES.iter().any(|(name,_,_)|*name=="dist/THIRD-PARTY-NOTICES.txt"));for(_,bytes,hash)in FILES{assert_eq!(format!("{:x}",Sha256::digest(bytes)),*hash);}}
}
