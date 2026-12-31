# Crates that omit the upstream license file from the published .crate archive.
# Review each version against the repository revision in .cargo_vcs_info.json.
# Empty arrays mean no separate copyright line was found in the available sources.
# Keep Cargo's authors as authors, never invent a copyright holder or year.
@{
    MIT = @{
        # AccessKit LICENSE-MIT and the copyright lines in each crate's src/.
        'accesskit v0.24.1' = @(
            'Copyright 2021 The AccessKit Authors. All rights reserved.'
            'Copyright 2023 The AccessKit Authors. All rights reserved.'
            'Copyright 2018 The kurbo Authors.'
            'Copyright 2018 The Chromium Authors. All rights reserved.'
        )
        'accesskit_consumer v0.38.0' = @(
            'Copyright 2021 The AccessKit Authors. All rights reserved.'
            'Copyright 2022 The AccessKit Authors. All rights reserved.'
            'Copyright 2023 The AccessKit Authors. All rights reserved.'
            'Copyright 2018 The Chromium Authors. All rights reserved.'
            'Copyright 2021 The Chromium Authors. All rights reserved.'
        )
        'accesskit_macos v0.26.3' = @(
            'Copyright 2022 The AccessKit Authors. All rights reserved.'
            'Copyright 2023 The AccessKit Authors. All rights reserved.'
            'Copyright 2018 The Chromium Authors. All rights reserved.'
        )
        'accesskit_windows v0.34.0' = @(
            'Copyright 2021 The AccessKit Authors. All rights reserved.'
            'Copyright 2022 The AccessKit Authors. All rights reserved.'
            'Copyright 2023 The AccessKit Authors. All rights reserved.'
            'Copyright 2024 The AccessKit Authors. All rights reserved.'
            'Copyright 2021 The Chromium Authors. All rights reserved.'
        )

        # objc2's older LICENSE.txt and later LICENSE.md (which links to MIT).
        'objc-sys v0.3.5' = @('Copyright (c) Steven Sheldon')
        'objc2 v0.5.3' = @('Copyright (c) Steven Sheldon')
        'objc2-app-kit v0.2.2' = @('Copyright (c) Steven Sheldon')
        'objc2-foundation v0.2.2' = @('Copyright (c) Steven Sheldon')
        'block2 v0.6.2' = @()
        'dispatch2 v0.3.1' = @()
        'objc2 v0.6.5' = @()
        'objc2-app-kit v0.3.2' = @()
        'objc2-core-foundation v0.3.2' = @()
        'objc2-core-graphics v0.3.2' = @()
        'objc2-core-text v0.3.2' = @()
        'objc2-core-video v0.3.2' = @()
        'objc2-encode v4.1.0' = @()
        'objc2-foundation v0.3.2' = @()
        'objc2-metal v0.3.2' = @()
        'objc2-quartz-core v0.3.2' = @()
        'objc2-security v0.3.2' = @()
        'objc2-uniform-type-identifiers v0.3.2' = @()
        'objc2-user-notifications v0.3.2' = @()

        # Upstream LICENSE / LICENSE-MIT and Pathfinder source headers.
        'lyon_geom v1.0.20' = @('Copyright (c) 2013 Nicolas Silva')
        'lyon_path v1.0.19' = @('Copyright (c) 2013 Nicolas Silva')
        'pathfinder_geometry v0.5.1' = @(
            'Copyright © 2019 The Pathfinder Project Developers.'
            'Copyright © 2020 The Pathfinder Project Developers.'
        )
        'pathfinder_simd v0.5.7' = @(
            'Copyright (c) 2010 The Rust Project Developers'
            'Copyright © 2019 The Pathfinder Project Developers.'
        )
        'profiling v1.0.18' = @('Copyright (c) 2020 Philip Degarmo and other contributors')
        'seahash v4.1.0' = @() # MIT and authors in Cargo.toml.orig.
        'svg_fmt v0.4.5' = @('Copyright (c) 2019 Nicolas Silva')
        'taffy v0.16.1' = @('Copyright (c) 2018 Visly Inc.', 'Copyright (c) 2026 Taffy Authors')
    }

    # AccessKit LICENSE.chromium and rustls/webpki third-party/chromium/LICENSE
    # are identical at the pinned revisions.
    Chromium = @{
        'accesskit' = '0.24.1'
        'accesskit_consumer' = '0.38.0'
        'accesskit_macos' = '0.26.3'
        'accesskit_windows' = '0.34.0'
        'rustls-webpki' = '0.103.17'
    }
}
