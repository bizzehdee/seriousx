Excerpt of mpv DOCS/man/options.rst at commit afd386480c27e8556e9fdef503a9ca82ab754d4f, https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/DOCS/man/options.rst, retrieved 2026-12-11.

``--scale=<filter>``
    The filter function to use when upscaling video.

    ``bilinear``
        Bilinear hardware texture filtering (fastest, very low quality). This is
        the default when using the ``fast`` profile.

    ``lanczos``
        Lanczos scaling. Provides good balance between quality and performance.
        This is the default for ``scale``. The number of taps can be controlled
        with ``scale-radius``, but is best left unchanged.

        (This filter is an alias for ``sinc``-windowed ``sinc``)

    ``ewa_lanczos``
        Elliptic weighted average Lanczos scaling. Also known as Jinc.
        Relatively slow, but very good quality. The radius can be controlled
        with ``scale-radius``. Increasing the radius makes the filter sharper
        but adds more ringing.

        (This filter is an alias for ``jinc``-windowed ``jinc``)

    ``ewa_lanczossharp``
        A slightly sharpened version of ``ewa_lanczos``. This is the default
        when using the ``high-quality`` profile. Blur value determined by method
        originally developed by Nicolas Robidoux for Image Magick, see:
        https://www.imagemagick.org/discourse-server/viewtopic.php?p=89068#p89068

    ``ewa_lanczos4sharpest``
        Very sharp scaler, but also slightly slower than ``ewa_lanczossharp``.
        Prone to ringing, so it's recommended to combine this with an
        anti-ringing shader. On ``--vo=gpu-next``, setting this filter enables
        built-in anti-ringing, so no extra action needs to be taken.

        For more details, see:
        https://www.imagemagick.org/discourse-server/viewtopic.php?p=128587#p128587

    ``mitchell``
        Mitchell-Netravali. Piecewise cubic filter with a support of radius 2.0.
        Provides a balanced compromise of all scaling artifacts. This filter has
        both ``B`` and ``C`` set to ``1/3``. The ``B`` and ``C`` parameters can
        be controlled with ``--scale-param1`` and ``--scale-param2``.

    ``hermite``
        Hermite spline. Similar to ``bicubic`` but with ``B`` set to ``0.0``.
        This filter has the special property of having a support of radius 1.0,
        making it very fast in comparison, but prone to blocking. This is the
        default for ``--dscale``.

    ``catmull_rom``
        Catmull-Rom spline. Similar to ``mitchell``, but with ``B`` and ``C``
        set to ``0.0`` and ``0.5`` respectively. This filter is sharper than
        ``mitchell``, but prone to ringing.

    ``oversample``
        A version of nearest neighbour that (naively) oversamples pixels, so
        that pixels overlapping edges get linearly interpolated instead of
        rounded. This essentially removes the small imperfections and judder
        artifacts caused by nearest-neighbour interpolation, in exchange for
        adding some blur. This can also be used for frame mixing, where it
        is commonly known as "smoothmotion" (see ``--tscale``).

    ``linear``
        A ``--tscale`` filter.

    There are some more filters, but most are not as useful. For a complete
    list, pass ``help`` as value, e.g.::

        mpv --scale=help

``--cscale=<filter>``
    As ``--scale``, but for interpolating chroma information. If the image is
    not subsampled, this option is ignored entirely. If this option is unset,
    the filter implied by ``--scale`` will be applied.

``--dscale=<filter>``
    Like ``--scale``, but apply these filters on downscaling instead.

``--tscale=<filter>``
    The filter used for interpolating the temporal axis (frames). This is only

``--correct-downscaling``
    When using convolution based filters, extend the filter size when
    downscaling. Increases quality, but reduces performance while downscaling.
    Enabled by default.

    This will perform slightly sub-optimally for anamorphic video (but still
    better than without it) since it will extend the size to match only the
    milder of the scale factors between the axes.

    Note: this option is ignored when using bilinear downscaling with ``--vo=gpu``.

``--linear-downscaling``
    Scale in linear light when downscaling. It should only be used with a
