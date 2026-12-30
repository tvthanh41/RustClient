mod dialog_sysmsg;
mod friends;
mod interactive;
mod mail;
mod master_prentice;
mod notify;
mod team;

use crate::codec::{PacketReader, PacketWriter};
use crate::error::ProtocolError;

pub use dialog_sysmsg::{
    C2sPlayerSelectResult, S2cPlayerShowChat, S2cServerGateMessageSync, S2cSystemMessageFormat2,
    S2cSystemMessageParam, S2cSystemMessageText,
};
pub use friends::{S2cFriendRelationGroup, S2cFriendRelationMember, S2cFriendRelationSync};
pub use interactive::{
    C2sInteractiveApply, C2sInteractiveClean, C2sInteractiveReply, S2cInteractiveCleanSync,
    S2cInteractiveFlagSync, S2cInteractiveRequest, S2cInteractiveResponse,
};
pub use mail::{C2sActCdkGetAward, C2sActiveCode, C2sMailOperation, S2cMailOperation};
pub use master_prentice::{
    C2sMasterPrentice, MasterPrenticeChild, MasterPrenticeMapEntry, MasterPrenticeNode,
    MasterPrenticePendingEntry, S2cMasterPrenticeSync,
};
pub use notify::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sNotifySubKind, C2sNotifySubOpcode,
    C2sOnNotifyString, S2cNotifyBig,
};
pub use team::{
    C2sTeamCmd, S2cTeamMemberPos, S2cTeamSnapshotMember, S2cTeamSync, S2cTeamSyncEvent, TeamSubCmd,
};

#[inline]
pub(super) fn expect_exact_payload_len(
    opcode: u8,
    actual: usize,
    expected: usize,
) -> Result<(), ProtocolError> {
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}

pub(super) fn read_nul_tcvn3_str(reader: &mut PacketReader<'_>) -> Result<String, ProtocolError> {
    let rem = reader.remaining_slice();
    let Some(nul_idx) = rem.iter().position(|&b| b == 0) else {
        return Err(ProtocolError::UnexpectedEof {
            expected: rem.len() + 1,
            actual: rem.len(),
        });
    };
    let bytes = reader.read_bytes(nul_idx + 1)?;
    Ok(jx2_data::tcvn3_to_utf8(&bytes[..nul_idx]))
}

pub(super) fn read_nul_tcvn3_list(
    reader: &mut PacketReader<'_>,
) -> Result<Vec<String>, ProtocolError> {
    let mut names = Vec::new();
    loop {
        let s = read_nul_tcvn3_str(reader)?;
        if s.is_empty() {
            break;
        }
        names.push(s);
    }
    Ok(names)
}

pub(super) fn write_nul_tcvn3_list(
    writer: &mut PacketWriter,
    names: &[String],
    context: &'static str,
) -> Result<(), ProtocolError> {
    for name in names {
        if name.is_empty() {
            return Err(ProtocolError::InvalidField(context));
        }
        writer.write_null_terminated_tcvn3_str(name);
    }
    writer.write_u8(0);
    Ok(())
}

pub(super) fn check_fixed_s2c_header(
    reader: &mut PacketReader<'_>,
    opcode: u8,
    expected: usize,
) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let got = reader.read_u8()?;
    if got != opcode {
        return Err(ProtocolError::UnknownS2cOpcode(got));
    }
    if actual != expected {
        return Err(ProtocolError::LengthMismatch {
            opcode,
            expected,
            actual,
        });
    }
    Ok(())
}
