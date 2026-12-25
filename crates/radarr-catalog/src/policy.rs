//! Safety policies: the presets every operation picks from.

/// An operation's safety policy.
///
/// It is the only source of an MCP tool's annotations (`readOnlyHint`,
/// `destructiveHint`, `idempotentHint`, `openWorldHint`) and of the CLI's
/// destructive confirmation. Operations use one of the associated presets,
/// never a hand-built value.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is one of the four independent MCP tool hints"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// The operation only reads.
    pub read_only: bool,
    /// The operation may destroy data or interrupt service.
    pub destructive: bool,
    /// Repeating the operation with the same input has no further effect.
    pub idempotent: bool,
    /// The operation may reach services outside Radarr, such as TMDB,
    /// indexers or download clients.
    pub open_world: bool,
}

impl Policy {
    /// Reads Radarr's own state.
    pub const READ: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
    };
    /// Reads through a service outside Radarr, such as a TMDB lookup, a live
    /// indexer search or the list of Radarr updates.
    pub const SEARCH: Self = Self {
        open_world: true,
        ..Self::READ
    };
    /// Creates something without reaching outside Radarr.
    pub const CLOSED_CREATE: Self = Self {
        read_only: false,
        destructive: false,
        idempotent: false,
        open_world: false,
    };
    /// Replaces something without reaching outside Radarr.
    pub const CLOSED_UPDATE: Self = Self {
        idempotent: true,
        ..Self::CLOSED_CREATE
    };
    /// Creates something whose creation reaches a service outside Radarr.
    pub const EXTERNAL_CREATE: Self = Self {
        open_world: true,
        ..Self::CLOSED_CREATE
    };
    /// Replaces something whose validation reaches a service outside
    /// Radarr, such as a provider Radarr tests before saving.
    pub const EXTERNAL_UPDATE: Self = Self {
        idempotent: true,
        ..Self::EXTERNAL_CREATE
    };
    /// Grabs, retries, provider tests and queued commands that reach a
    /// service outside Radarr.
    pub const EXTERNAL_ACTION: Self = Self::EXTERNAL_CREATE;
    /// An external action or queued command that can lose data, such as
    /// moving files on import or running an arbitrary command.
    pub const DESTRUCTIVE_EXTERNAL_ACTION: Self = Self {
        destructive: true,
        ..Self::EXTERNAL_ACTION
    };
    /// Replaces state in a way that loses data.
    pub const DESTRUCTIVE_UPDATE: Self = Self {
        destructive: true,
        ..Self::CLOSED_UPDATE
    };
    /// Permanently deletes something.
    pub const DELETE: Self = Self {
        read_only: false,
        destructive: true,
        idempotent: true,
        open_world: false,
    };
    /// Permanently deletes something, reaching a service outside Radarr,
    /// such as a download in the download client.
    pub const EXTERNAL_DELETE: Self = Self {
        open_world: true,
        ..Self::DELETE
    };
    /// Restarts or stops the Radarr process.
    pub const PROCESS_ACTION: Self = Self {
        read_only: false,
        destructive: true,
        idempotent: false,
        open_world: false,
    };

    /// Returns whether the operation is destructive, so the CLI prompts and
    /// the MCP server asks for confirmation before running it.
    #[must_use]
    pub const fn needs_confirmation(&self) -> bool {
        self.destructive
    }
}

#[cfg(test)]
mod tests {
    use super::Policy;

    #[test]
    fn only_destructive_presets_need_confirmation() {
        assert!(Policy::DELETE.needs_confirmation());
        assert!(Policy::EXTERNAL_DELETE.needs_confirmation());
        assert!(Policy::DESTRUCTIVE_UPDATE.needs_confirmation());
        assert!(Policy::DESTRUCTIVE_EXTERNAL_ACTION.needs_confirmation());
        assert!(Policy::PROCESS_ACTION.needs_confirmation());
        for policy in [
            Policy::READ,
            Policy::SEARCH,
            Policy::CLOSED_CREATE,
            Policy::CLOSED_UPDATE,
            Policy::EXTERNAL_CREATE,
            Policy::EXTERNAL_UPDATE,
            Policy::EXTERNAL_ACTION,
        ] {
            assert!(!policy.needs_confirmation(), "{policy:?}");
        }
    }

    #[test]
    fn presets_carry_their_standard_hints() {
        let hints = |p: Policy| (p.read_only, p.destructive, p.idempotent, p.open_world);
        assert_eq!(hints(Policy::READ), (true, false, true, false));
        assert_eq!(hints(Policy::SEARCH), (true, false, true, true));
        assert_eq!(hints(Policy::CLOSED_CREATE), (false, false, false, false));
        assert_eq!(hints(Policy::CLOSED_UPDATE), (false, false, true, false));
        assert_eq!(hints(Policy::EXTERNAL_CREATE), (false, false, false, true));
        assert_eq!(hints(Policy::EXTERNAL_UPDATE), (false, false, true, true));
        assert_eq!(Policy::EXTERNAL_ACTION, Policy::EXTERNAL_CREATE);
        assert_eq!(
            hints(Policy::DESTRUCTIVE_EXTERNAL_ACTION),
            (false, true, false, true)
        );
        assert_eq!(hints(Policy::PROCESS_ACTION), (false, true, false, false));
        assert_eq!(
            hints(Policy::DESTRUCTIVE_UPDATE),
            (false, true, true, false)
        );
        assert_eq!(hints(Policy::DELETE), (false, true, true, false));
        assert_eq!(hints(Policy::EXTERNAL_DELETE), (false, true, true, true));
    }
}
