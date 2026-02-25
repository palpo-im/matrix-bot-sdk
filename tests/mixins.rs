use matrix_bot_sdk::mixins::{
    AutojoinUpgradedRoomsMixin, DefaultAutojoinRoomsMixin, DefaultAutojoinUpgradedRoomsMixin,
};

#[test]
fn default_autojoin_rooms_mixin_can_be_created() {
    let _mixin = DefaultAutojoinRoomsMixin::default();
}

#[test]
fn default_autojoin_upgraded_rooms_mixin_can_be_created() {
    let _mixin = DefaultAutojoinUpgradedRoomsMixin::default();
}

#[test]
fn default_autojoin_upgraded_rooms_mixin_implements_trait() {
    // Verify the struct can be used as trait object
    let mixin: Box<dyn AutojoinUpgradedRoomsMixin> =
        Box::new(DefaultAutojoinUpgradedRoomsMixin::default());
    // The trait object compiles, which confirms the implementation
    let _ = mixin;
}

#[test]
fn default_autojoin_rooms_mixin_is_debug() {
    let mixin = DefaultAutojoinRoomsMixin::default();
    let _ = format!("{:?}", mixin);
}

#[test]
fn default_autojoin_upgraded_rooms_mixin_is_debug() {
    let mixin = DefaultAutojoinUpgradedRoomsMixin::default();
    let _ = format!("{:?}", mixin);
}
