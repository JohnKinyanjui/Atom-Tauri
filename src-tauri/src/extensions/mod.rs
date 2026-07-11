mod manifest;
mod marketplace;
mod scanner;
mod theme;
mod vsix;

pub(crate) use marketplace::{
    install as install_marketplace_extension, search as search_marketplace, MarketplaceSearchDto,
};
pub(crate) use scanner::{scan_extension_directory, ExtensionScanResult, RegisteredResource};
pub(crate) use theme::load as load_theme;
pub(crate) use vsix::{install as install_vsix, uninstall as uninstall_extension};
