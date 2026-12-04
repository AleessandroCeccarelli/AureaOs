# SPDX-License-Identifier: GPL-3.0-or-later
# AureaOS openQA test distribution entry point.
use Mojo::Base -strict;
use testapi;
use autotest;

autotest::loadtest 'tests/boot_to_desktop.pm';

1;
