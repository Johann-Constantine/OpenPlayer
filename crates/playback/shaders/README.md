# Shader sources

These separate original sources are distributed with their own notices and terms. Retain all headers and accompanying licenses in packages. The MIT core can be rebuilt with replacement shaders by replacing the corresponding files and rebuilding the executable. There is no encryption or restriction on debugging modifications. The runtime extracts only selected files for mpv. No network or model downloads.

* [OpenPlayer Smart Enhance](OpenPlayer_Smart_Enhance.glsl) is original MIT-licensed OpenPlayer code. It uses a single MAIN hook and bounded libplacebo uniforms. No Android code or assets are included.
* bloc97 Anime4K v4.0.1, MIT, © 2019 and later years per file. Include Anime4K-LICENSE. MAIN restoration, denoising, highlight clamp, conditional CNN enlargement and pre-downscale helpers.
* igv FSRCNNX 1.1 (tag 1aa11ab0e1fc12741fdb84cef31da5619a478670), © 2017–2021 igv and Shiandow's KrigBilateral via igv are LGPL-3.0-or-later under their individual headers. LUMA and CHROMA respectively. Include GPL-3 and LGPL-3 and provide corresponding shader source to recipients under these terms.
* bacondither adaptive sharpen 2021-10-17 via igv, © 2015–2021, two clause BSD terms as printed in source. Reproduce notice and disclaimer in binary distributions. OUTPUT. OpenPlayer can set the documented curve_height constant at load time. This folder contains the unchanged upstream bytes.

All use libmpv gpu-next with libplacebo via D3D11 in OpenPlayer. See [format, cost and resolution restrictions](../../../docs/stage-4-research.md).

| Original source | SHA-256 |
|---|---|
| [Anime4K_AutoDownscalePre_x2.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Upscale/Anime4K_AutoDownscalePre_x2.glsl) | `8c58291740146bd766a4d73f132775a797fe80f7d07919b5d767e27a5dc85656` |
| [Anime4K_AutoDownscalePre_x4.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Upscale/Anime4K_AutoDownscalePre_x4.glsl) | `5af62d8cd844916dc1126613e13bad3beab195787f93a71200b47c6ec78f2e41` |
| [Anime4K_Clamp_Highlights.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Restore/Anime4K_Clamp_Highlights.glsl) | `a2a9bf7fbc1d75d09660ca2e701e4d7fb0cf5457b94da47e1825032fa2b3671a` |
| [Anime4K_Denoise_Bilateral_Mean.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Denoise/Anime4K_Denoise_Bilateral_Mean.glsl) | `bdcbc73cecdbc2fda879824cad822c70cc89c9e93d747fa740c1301c3d270dee` |
| [Anime4K_Restore_CNN_M.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Restore/Anime4K_Restore_CNN_M.glsl) | `67ea3ed26539e8de3b7d307688535d2ff17e8d147e11dda0247da7770dbecf41` |
| [Anime4K_Restore_CNN_Soft_M.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Restore/Anime4K_Restore_CNN_Soft_M.glsl) | `a78a2c76898e08e09e442a9628c64208c26e8e15789649b8755223f009794c02` |
| [Anime4K_Upscale_CNN_x2_M.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Upscale/Anime4K_Upscale_CNN_x2_M.glsl) | `716e02098a68f0d648761f2b96b4dd139e1cb09b174bb369fca3aa34328fff7e` |
| [Anime4K_Upscale_CNN_x2_S.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Upscale/Anime4K_Upscale_CNN_x2_S.glsl) | `4c53ec2e287908f7ee7bcb266b0170421626d663576468b7d7dafc62962649a4` |
| [Anime4K_Upscale_Denoise_CNN_x2_M.glsl](https://raw.githubusercontent.com/bloc97/Anime4K/4029bf701ecaa15f163cdc49cffe5501c1acf410/glsl/Upscale%2BDenoise/Anime4K_Upscale_Denoise_CNN_x2_M.glsl) | `8c72b042e2301fe66a45c3089720459148e2504cd72af16f9c0d5017ff14181e` |
| [FSRCNNX_x2_8-0-4-1.glsl](https://github.com/igv/FSRCNN-TensorFlow/releases/download/1.1/FSRCNNX_x2_8-0-4-1.glsl) | `e800dbc5c1c95185cc82216c597724533ff5f2880179f256eef600f03e8dc2ae` |
| [KrigBilateral.glsl](https://gist.githubusercontent.com/igv/a015fc885d5c22e6891820ad89555637/raw/d7f39734d6aff4c0989f32a4530b1b010e64bda3/KrigBilateral.glsl) | `8a4798abb77b83646fce0d71985ddfd14c9806e3be486e8fc7f5a5a8bd940cb0` |
| [adaptive-sharpen.glsl](https://gist.githubusercontent.com/igv/8a77e4eb8276753b54bb94c1c50c317e/raw/f496fcc10f7e9602ff9fd12f6ab4930ffb3ac470/adaptive-sharpen.glsl) | `827fb3d662ac9a91b4075e9117fe6e1dbc1c06d85959ba719cdb954dfb7fb8e4` |
