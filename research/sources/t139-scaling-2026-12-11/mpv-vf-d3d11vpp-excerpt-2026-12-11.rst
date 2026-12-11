Excerpt of mpv DOCS/man/vf.rst at commit afd386480c27e8556e9fdef503a9ca82ab754d4f, https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/DOCS/man/vf.rst, retrieved 2026-12-11.

``d3d11vpp``
    Direct3D 11 video post-processing. Requires a D3D11 context and works best
    with hardware decoding. Software frames are automatically uploaded to hardware
    for processing.

    ``format``
        Convert to the selected image format, e.g., nv12, p010, etc. (default: don't change).
        Format names can be queried with ``--vf=d3d11vpp=format=help``.
        Note that only a limited subset is supported, and actual support depends
        on your hardware. Normally, this shouldn't be changed unless some
        processing only works with a specific format, in which case it can be
        selected here.
    ``deint=<yes|no>``
        Whether deinterlacing is enabled (default: no).
    ``scale``
        Scaling factor for the video frames (default: 1.0).
    ``scaling-mode=<standard,intel,nvidia>``
        Select the scaling mode to be used. Note that this only enables the
        appropriate processing extensions; whether it actually works or not
        depends on your hardware and the settings in your GPU driver's control
        panel (default: standard).

        standard
            Default scaling mode as decided by d3d11vpp implementation.
        intel
            Intel Video Super Resolution.
        nvidia
            NVIDIA RTX Super Resolution.
    ``interlaced-only=<yes|no>``
        If ``yes``, only deinterlace frames marked as interlaced (default: no).
    ``mode=<blend|bob|adaptive|mocomp|ivtc|none>``
        Tries to select a video processor with the given processing capability.
        If a video processor supports multiple capabilities, it is not guaranteed
        which algorithm will actually be selected, this is left to the driver.
        However, ``blend`` and ``bob`` modes are enforced by not passing reference
        frames and adjusting the output frame rate. The other modes are used to
        select an appropriate video processor, but the algorithm chosen depends
        on the driver and the content. ``ivtc`` mode outputs at the half rate.

    .. note::

        ``ivtc`` mode only performs field matching and does not drop duplicate
        frames. Duplicated frames can be removed manually using the ``decimate``
        filter: ``--vf=d3d11vpp="deint:mode=ivtc,format=nv12,decimate=5"`` for
        3:2 pulldown cadence. ``format=nv12`` is required to download frames back
        to the CPU for decimation, the format should match the underlying format
        of the d3d11 frame.

    ``nvidia-true-hdr``
        Enable NVIDIA RTX Video HDR processing. This only converts SDR to HDR,
        so it is ignored when the source is already HDR.

``amf_frc``
    AMD Frame Rate Conversion filter. Requires AMD hardware and drivers
    supporting AMF FRC.

    AMF FRC is a technique for achieving high-end video frame rate conversion
    results from lower frame rate video inputs. The filter doubles the input
    frame rate by generating intermediate frames.

    AMF FRC only supports D3D11 input currently. Use `--hwdec=d3d11va` or
    `--vf-pre=format=d3d11` to upload the data. `--d3d11va-zero-copy` is also
    recommended for better performance.

    ``profile=<auto|low|high|super>``
        Selects the quality profile for frame rate conversion.

        ``auto`` (default)
            Select profile based on input resolution. Uses ``high`` for
            resolutions up to 1440p, and ``super`` for 1440p and higher.
        ``low``
            Less levels of hierarchical motion search. Only recommended for
            extremely low resolutions.
        ``high``
            Recommended for any resolution up to 1440p.
        ``super``
            More levels of hierarchical motion search. Recommended for
            resolutions 1440p or higher.

    ``mv-search=<native|performance>``
        Selects the motion vector search mode.

        ``native`` (default)
            Conduct motion search on the full resolution of source images.
        ``performance``
            Conduct motion search on the down scaled source images.
            Recommended for APU or low end GPU for better performance.

    ``fallback``
        In case confidence is too low to do interpolation, fall back to simple
        frame blending. If not set, the filter will repeat the last frame instead.
