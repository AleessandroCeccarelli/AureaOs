// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure window-tiling geometry.
//!
//! This module has no Smithay, Wayland, or renderer dependency. It converts
//! an output work area and an ordered set of windows into logical rectangles.
//! The compositor applies those rectangles; the shell owns user preferences.

pub mod drag;
pub mod snap_assist;
pub mod snap_bar;
pub mod snap_layout;

/// Window placement policy selected for a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TilingMode {
    /// Automatically arrange mapped windows using deterministic splits.
    #[default]
    Automatic,
    /// Apply the split proportions explicitly supplied by the user.
    Manual,
    /// Keep windows at the same workspace size and position, preserving visual stacking.
    Stacking,
    /// Do not alter window geometry.
    Floating,
}

/// Orientation of a binary split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

/// A logical rectangle in compositor coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl TileRect {
    /// Creates a rectangle only when its dimensions are positive.
    pub fn new<X, Y, W, H>(x: X, y: Y, width: W, height: H) -> Option<Self>
    where
        X: TryInto<i32>,
        Y: TryInto<i32>,
        W: TryInto<i32>,
        H: TryInto<i32>,
    {
        let rect = Self {
            x: x.try_into().ok()?,
            y: y.try_into().ok()?,
            width: width.try_into().ok()?,
            height: height.try_into().ok()?,
        };
        (rect.width > 0 && rect.height > 0).then_some(rect)
    }

    fn inset(self, gap: i32) -> Option<Self> {
        let twice_gap = gap.saturating_mul(2);
        Self::new(
            self.x.saturating_add(gap),
            self.y.saturating_add(gap),
            self.width.saturating_sub(twice_gap),
            self.height.saturating_sub(twice_gap),
        )
    }
}

/// A user-adjustable split between two groups of windows.
///
/// The ratio is expressed in thousandths: 500 means 50/50 and 600 means 60/40.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitRatio(u16);

impl SplitRatio {
    pub const EVEN: Self = Self(500);

    /// Creates a ratio in the inclusive range 10/90 through 90/10.
    pub fn new(per_mille: u16) -> Option<Self> {
        (100..=900).contains(&per_mille).then_some(Self(per_mille))
    }

    pub const fn per_mille(self) -> u16 {
        self.0
    }
}

/// Geometry preferences consumed by the tiling engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TilingConfig {
    pub mode: TilingMode,
    pub axis: SplitAxis,
    pub master_ratio: SplitRatio,
    pub gap: i32,
}

impl Default for TilingConfig {
    fn default() -> Self {
        Self {
            // Preserve the existing floating desktop until a workspace opts in.
            mode: TilingMode::Floating,
            axis: SplitAxis::Horizontal,
            master_ratio: SplitRatio::EVEN,
            gap: 8,
        }
    }
}

/// A window's stable caller-owned identifier and its assigned tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileAssignment<Id> {
    pub window: Id,
    pub rect: TileRect,
}

/// Computes a deterministic balanced binary split for an ordered window list.
///
/// The first window receives the master area. Remaining windows are divided
/// recursively, alternating split orientation. Every returned rectangle is
/// positive and separated by the configured gap. Pass only normal mapped
/// toplevels eligible for tiling.
pub fn automatic_layout<Id: Clone>(
    work_area: TileRect,
    windows: &[Id],
    config: TilingConfig,
) -> Vec<TileAssignment<Id>> {
    if config.mode == TilingMode::Floating
        || windows.is_empty()
        || work_area.width <= 0
        || work_area.height <= 0
    {
        return Vec::new();
    }

    let gap = config.gap.clamp(0, 128);
    let Some(area) = work_area.inset(gap) else {
        return Vec::new();
    };

    // Stacking deliberately assigns the same usable area to every window.
    // Return before selecting split parameters: this mode has no split axis.
    let mut result = Vec::with_capacity(windows.len());
    if config.mode == TilingMode::Stacking {
        result.extend(
            windows
                .iter()
                .cloned()
                .map(|window| TileAssignment { window, rect: area }),
        );
        return result;
    }

    // Automatic mode derives both orientation and master proportion from
    // the actual output geometry. This naturally adapts to 4:3, 16:9,
    // 21:9 and portrait displays without hard-coded pixel dimensions.
    // Manual mode always honors the user's explicit axis and ratio.
    let (axis, master_ratio) = match config.mode {
        TilingMode::Automatic => (
            if area.width >= area.height {
                SplitAxis::Horizontal
            } else {
                SplitAxis::Vertical
            },
            automatic_master_ratio(work_area),
        ),
        TilingMode::Manual => (config.axis, config.master_ratio),
        TilingMode::Stacking => unreachable!("stacking mode returned before split selection"),
        TilingMode::Floating => return Vec::new(),
    };
    if windows.len() == 1 {
        result.push(TileAssignment {
            window: windows[0].clone(),
            rect: area,
        });
        return result;
    }

    let (master, stack) = split_rect(area, axis, master_ratio, gap);
    if let Some(rect) = master {
        result.push(TileAssignment {
            window: windows[0].clone(),
            rect,
        });
    }
    if let Some(stack) = stack {
        split_balanced(
            stack,
            &windows[1..],
            alternate_axis(axis),
            SplitRatio::EVEN,
            gap,
            &mut result,
        );
    }
    result
}

/// Selects a comfortable master proportion from the logical output shape.
/// The returned value is used only in automatic mode.
fn automatic_master_ratio(area: TileRect) -> SplitRatio {
    let aspect = f64::from(area.width) / f64::from(area.height);
    let per_mille = if aspect >= 2.1 {
        650
    } else if aspect >= 1.6 {
        600
    } else {
        500
    };
    SplitRatio::new(per_mille).expect("automatic ratios are within the validated range")
}

fn alternate_axis(axis: SplitAxis) -> SplitAxis {
    match axis {
        SplitAxis::Horizontal => SplitAxis::Vertical,
        SplitAxis::Vertical => SplitAxis::Horizontal,
    }
}

fn split_rect(
    area: TileRect,
    axis: SplitAxis,
    ratio: SplitRatio,
    gap: i32,
) -> (Option<TileRect>, Option<TileRect>) {
    match axis {
        SplitAxis::Horizontal => {
            let available = area.width.saturating_sub(gap);
            let first = ((i64::from(available) * i64::from(ratio.0)) / 1000) as i32;
            let second = available.saturating_sub(first);
            (
                TileRect::new(area.x, area.y, first, area.height),
                TileRect::new(
                    area.x.saturating_add(first).saturating_add(gap),
                    area.y,
                    second,
                    area.height,
                ),
            )
        }
        SplitAxis::Vertical => {
            let available = area.height.saturating_sub(gap);
            let first = ((i64::from(available) * i64::from(ratio.0)) / 1000) as i32;
            let second = available.saturating_sub(first);
            (
                TileRect::new(area.x, area.y, area.width, first),
                TileRect::new(
                    area.x,
                    area.y.saturating_add(first).saturating_add(gap),
                    area.width,
                    second,
                ),
            )
        }
    }
}

fn split_balanced<Id: Clone>(
    area: TileRect,
    windows: &[Id],
    axis: SplitAxis,
    ratio: SplitRatio,
    gap: i32,
    output: &mut Vec<TileAssignment<Id>>,
) {
    if windows.is_empty() {
        return;
    }
    if windows.len() == 1 {
        output.push(TileAssignment {
            window: windows[0].clone(),
            rect: area,
        });
        return;
    }

    let first_count = windows.len().div_ceil(2);
    let (first_area, second_area) = split_rect(area, axis, ratio, gap);
    if let (Some(first_area), Some(second_area)) = (first_area, second_area) {
        split_balanced(
            first_area,
            &windows[..first_count],
            alternate_axis(axis),
            ratio,
            gap,
            output,
        );
        split_balanced(
            second_area,
            &windows[first_count..],
            alternate_axis(axis),
            ratio,
            gap,
            output,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    fn automatic_config() -> TilingConfig {
        TilingConfig {
            mode: TilingMode::Automatic,
            ..TilingConfig::default()
        }
    }

    #[test]
    fn one_window_uses_the_inset_work_area() {
        let layout = automatic_layout(area(), &[7], automatic_config());
        assert_eq!(
            layout,
            vec![TileAssignment {
                window: 7,
                rect: TileRect {
                    x: 8,
                    y: 8,
                    width: 1904,
                    height: 1064
                },
            }]
        );
    }

    #[test]
    fn two_windows_respect_master_ratio_and_gap() {
        let layout = automatic_layout(
            area(),
            &[1, 2],
            TilingConfig {
                mode: TilingMode::Manual,
                axis: SplitAxis::Horizontal,
                master_ratio: SplitRatio::new(600).unwrap(),
                ..TilingConfig::default()
            },
        );
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].rect.x, 8);
        assert_eq!(
            layout[1].rect.x,
            layout[0].rect.x + layout[0].rect.width + 8
        );
        assert_eq!(layout[0].rect.width, 1137);
    }

    #[test]
    fn automatic_master_ratio_adapts_to_common_monitor_aspect_ratios() {
        let four_three = TileRect::new(0, 0, 1440, 1080).unwrap();
        let sixteen_nine = TileRect::new(0, 0, 1920, 1080).unwrap();
        let twenty_one_nine = TileRect::new(2520, 0, 2520, 1080).unwrap();

        assert_eq!(automatic_master_ratio(four_three).per_mille(), 500);
        assert_eq!(automatic_master_ratio(sixteen_nine).per_mille(), 600);
        assert_eq!(automatic_master_ratio(twenty_one_nine).per_mille(), 650);
    }

    #[test]
    fn automatic_mode_adapts_split_direction_to_output_shape() {
        let landscape = automatic_layout(area(), &[1, 2], automatic_config());
        assert!(landscape[1].rect.x > landscape[0].rect.x);

        let portrait_area = TileRect::new(0, 0, 900, 1600).unwrap();
        let portrait = automatic_layout(portrait_area, &[1, 2], automatic_config());
        assert!(portrait[1].rect.y > portrait[0].rect.y);
    }

    #[test]
    fn manual_mode_uses_the_selected_split_direction_and_ratio() {
        let layout = automatic_layout(
            area(),
            &[1, 2],
            TilingConfig {
                mode: TilingMode::Manual,
                axis: SplitAxis::Vertical,
                master_ratio: SplitRatio::new(650).unwrap(),
                ..automatic_config()
            },
        );
        assert!(layout[1].rect.y > layout[0].rect.y);
        assert_eq!(layout[0].rect.height, 686);
    }

    #[test]
    fn floating_mode_does_not_assign_geometry() {
        let layout = automatic_layout(
            area(),
            &[1, 2, 3],
            TilingConfig {
                mode: TilingMode::Floating,
                ..TilingConfig::default()
            },
        );
        assert!(layout.is_empty());
    }

    #[test]
    fn stacking_mode_overlaps_windows_without_changing_their_order() {
        let ids = [3, 1, 2];
        let layout = automatic_layout(
            area(),
            &ids,
            TilingConfig {
                mode: TilingMode::Stacking,
                ..TilingConfig::default()
            },
        );
        assert_eq!(
            layout.iter().map(|tile| tile.window).collect::<Vec<_>>(),
            ids
        );
        assert!(layout.iter().all(|tile| tile.rect == layout[0].rect));
    }

    #[test]
    fn empty_or_too_small_work_areas_are_safe() {
        assert!(
            automatic_layout(
                TileRect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 10
                },
                &[1],
                TilingConfig::default()
            )
            .is_empty()
        );
        assert!(
            automatic_layout(
                TileRect {
                    x: 0,
                    y: 0,
                    width: 12,
                    height: 12
                },
                &[1],
                TilingConfig::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn ratios_outside_the_safe_range_are_rejected() {
        assert!(SplitRatio::new(99).is_none());
        assert!(SplitRatio::new(901).is_none());
        assert_eq!(SplitRatio::new(650).unwrap().per_mille(), 650);
    }

    #[test]
    fn recursive_layout_keeps_all_windows_when_space_allows() {
        let ids = [10, 11, 12, 13, 14];
        let layout = automatic_layout(area(), &ids, automatic_config());
        assert_eq!(
            layout.iter().map(|tile| tile.window).collect::<Vec<_>>(),
            ids
        );
        assert!(
            layout
                .iter()
                .all(|tile| tile.rect.width > 0 && tile.rect.height > 0)
        );
    }
}
