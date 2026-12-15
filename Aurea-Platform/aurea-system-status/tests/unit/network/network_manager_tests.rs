// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-system-status/src/network/network_manager.rs.
use super::*;

    #[test]
    fn network_manager_state_requires_connected_local_or_better() {
        assert!(!is_connected_local_or_better(0));
        assert!(!is_connected_local_or_better(20));
        assert!(!is_connected_local_or_better(30));
        assert!(!is_connected_local_or_better(40));
        assert!(is_connected_local_or_better(50));
        assert!(is_connected_local_or_better(60));
        assert!(is_connected_local_or_better(70));
    }

    #[test]
    fn ethernet_speed_maps_only_known_negotiated_rates() {
        assert_eq!(ethernet_speed(10), Some(DockEthernetSpeed::Mbps10));
        assert_eq!(ethernet_speed(100), Some(DockEthernetSpeed::Mbps100));
        assert_eq!(ethernet_speed(1000), Some(DockEthernetSpeed::Mbps1000));
        assert_eq!(ethernet_speed(2500), Some(DockEthernetSpeed::Gbps2_5));
        assert_eq!(ethernet_speed(10000), Some(DockEthernetSpeed::Gbps10));
        assert_eq!(ethernet_speed(0), None);
        assert_eq!(ethernet_speed(250), None);
        assert_eq!(ethernet_speed(5000), None);
    }

    #[test]
    fn wireless_signal_is_clamped_to_the_protocol_range() {
        assert_eq!(normalize_wireless_strength(0), 0);
        assert_eq!(normalize_wireless_strength(1), 1);
        assert_eq!(normalize_wireless_strength(75), 75);
        assert_eq!(normalize_wireless_strength(100), 100);
        assert_eq!(normalize_wireless_strength(255), 100);
    }

    #[test]
    fn status_channel_is_bounded_and_never_blocks_on_backpressure() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let disconnected = DockNetworkState::Disconnected;
        let unavailable = DockNetworkState::Unavailable;

        assert!(publish_latest(
            &sender,
            NetworkStatusEvent::Changed(disconnected)
        ));
        assert!(!publish_latest(
            &sender,
            NetworkStatusEvent::Changed(unavailable)
        ));
        assert_eq!(
            receiver.try_recv(),
            Ok(NetworkStatusEvent::Changed(disconnected))
        );
        assert!(publish_latest(
            &sender,
            NetworkStatusEvent::Changed(unavailable)
        ));
        assert_eq!(
            receiver.try_recv(),
            Ok(NetworkStatusEvent::Changed(unavailable))
        );
    }

    #[test]
    fn status_channel_reports_a_gone_consumer() {
        let (sender, receiver) = mpsc::sync_channel(1);
        drop(receiver);
        assert!(!publish_latest(
            &sender,
            NetworkStatusEvent::Changed(DockNetworkState::Unavailable)
        ));
    }
