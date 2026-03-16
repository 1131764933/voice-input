/*
 * Voice Input 语音输入工具 - 主程序代码详解
 *
 * 这个程序的工作流程：
 * 1. 加载 Whisper 语音识别模型
 * 2. 录制麦克风声音
 * 3. 实时识别语音内容
 * 4. 把识别结果复制到剪贴板
 * 5. 模拟 Ctrl+V 粘贴到光标位置
 */

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::process::Command;
use std::sync::{atomic::AtomicBool, Arc, Mutex};
use std::time::Duration;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

// ============================================================================
// 配置参数 - 这些可以根据需要修改
// ============================================================================

/// Whisper 模型文件路径
/// 可以换成其他模型，如 ggml-medium.bin、ggml-large.bin
const MODEL_PATH: &str = "/home/egama/桌面/whisper.cpp/models/ggml-small.bin";

/// 音频采样率
/// 16000 Hz 是 Whisper 要求的采样率，不要修改
const SAMPLE_RATE: u32 = 16000;

/// 最长录音时间（秒）
/// 超过这个时间会自动结束录音
const RECORD_SECONDS: u64 = 9;

/// 静音阈值
/// 低于这个值被认为是静音。值越小越灵敏。
/// 0.03 是一个比较合适的值
const SILENCE_THRESHOLD: f32 = 0.03;

/// 静音检测时间（毫秒）
/// 停止说话多少毫秒后自动结束录音
const SILENCE_DURATION_MS: u64 = 1000; // 1秒

// ============================================================================
// 主函数 - 程序的入口点
// ============================================================================

fn main() -> Result<()> {
    // 导入 Write trait，用于刷新输出
    use std::io::Write;

    // 设置 Whisper 日志级别为 error，避免输出太多调试信息
    std::env::set_var("WHISPER_LOG", "error");

    // 打印欢迎信息
    println!("🎙️  语音输入工具启动");
    std::io::stdout().flush().ok(); // 立即刷新输出
    println!("   模型路径: {}", MODEL_PATH);
    println!("   每次录音最长 {} 秒", RECORD_SECONDS);
    println!("   按 Ctrl+C 退出\n");

    // 加载 Whisper 模型
    // WhisperContext 是 Whisper 的主上下文，包含了模型数据
    println!("⏳ 正在加载语音识别模型，请稍候...");
    let ctx = WhisperContext::new_with_params(MODEL_PATH, WhisperContextParameters::default())
        .context("加载 Whisper 模型失败，请检查模型路径")?;
    println!("✅ 模型加载完成！\n");

    // 开始录音并识别
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("🔴 开始录音（{}秒）... 请说话", RECORD_SECONDS);

    // 调用录音+识别函数
    let text = record_and_recognize(&ctx, RECORD_SECONDS)?;

    // 处理识别结果
    if text.trim().is_empty() {
        // 没有识别到内容
        println!("⚠️  未识别到内容，请重试");
        Ok(())
    } else {
        // 识别成功
        println!("📝 识别结果: {}", text.trim());

        // 复制到剪贴板
        copy_to_clipboard(text.trim())?;

        // 模拟 Ctrl+V 粘贴
        paste_to_cursor()?;

        println!("✅ 已输入到光标位置！");
        Ok(())
    }
}

// ============================================================================
// 录音并实时识别函数
// 这是程序的核心功能
// ============================================================================

/// 录制音频并实时识别
///
/// 参数：
/// - ctx: Whisper 模型上下文
/// - max_seconds: 最长录音时间（秒）
///
/// 返回：识别到的文字
fn record_and_recognize(ctx: &WhisperContext, max_seconds: u64) -> Result<String> {
    // ------------------------------------------------------------
    // 第一步：获取麦克风设备
    // ------------------------------------------------------------
    let host = cpal::default_host(); // 获取系统默认音频主机
    let device = host.default_input_device().context("找不到麦克风设备")?;

    // 打印使用的麦克风信息
    if let Ok(desc) = device.description() {
        println!("   🎤 使用麦克风: {}", desc);
    }

    // ------------------------------------------------------------
    // 第二步：配置音频参数
    // ------------------------------------------------------------
    let config = cpal::StreamConfig {
        channels: 1,                            // 单声道（1个麦克风）
        sample_rate: SAMPLE_RATE,               // 采样率 16000 Hz
        buffer_size: cpal::BufferSize::Default, // 默认缓冲区大小
    };

    // ------------------------------------------------------------
    // 第三步：创建音频缓冲区
    //
    // Arc<Mutex<Vec<f32>>> 是一个线程安全的向量
    // 用于在音频回调和主线程之间共享录音数据
    // ------------------------------------------------------------
    let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let samples_clone = Arc::clone(&samples);

    // ------------------------------------------------------------
    // 第四步：创建控制标志
    //
    // AtomicBool: 原子布尔值，可以在多线程间安全使用
    // 用于控制录音是否继续
    // ------------------------------------------------------------
    let running = Arc::new(AtomicBool::new(true));
    let running_clone = Arc::clone(&running);

    // 用于检测静音开始时间
    let silence_start = Arc::new(Mutex::new(None::<std::time::Instant>));
    let silence_start_clone = Arc::clone(&silence_start);

    // 记录上一次检测到的音量（RMS）
    let last_rms = Arc::new(Mutex::new(0.0f32));
    let last_rms_clone = Arc::clone(&last_rms);

    // ------------------------------------------------------------
    // 第五步：创建音频输入流
    //
    // build_input_stream 创建了一个录音流
    // 回调函数会在每次有新音频数据时被调用
    // ------------------------------------------------------------
    let stream = device.build_input_stream(
        &config,
        // 音频数据回调函数
        // data: 音频样本（f32 类型的浮点数，范围 -1.0 到 1.0）
        move |data: &[f32], _| {
            // 将音频数据保存到缓冲区
            let mut buf = samples_clone.lock().unwrap();
            buf.extend_from_slice(data);

            // 计算音量（RMS - 均方根）
            // RMS = sqrt(sum(x^2) / n)
            let rms = (data.iter().map(|x| x * x).sum::<f32>() / data.len() as f32).sqrt();

            // 保存 RMS 值供主线程使用
            *last_rms_clone.lock().unwrap() = rms;

            // ------------------------------------------------------------
            // 静音检测逻辑
            // ------------------------------------------------------------
            if rms > SILENCE_THRESHOLD {
                // 有声音，清除静音开始时间
                *silence_start_clone.lock().unwrap() = None;
            } else {
                // 静音中
                if silence_start_clone.lock().unwrap().is_none() {
                    // 刚开始静音，记录开始时间
                    *silence_start_clone.lock().unwrap() = Some(std::time::Instant::now());
                } else if let Some(start) = *silence_start_clone.lock().unwrap() {
                    // 持续静音，检查是否超过阈值
                    if start.elapsed().as_millis() > SILENCE_DURATION_MS as u128 {
                        // 静音超过设定时间，停止录音
                        running_clone.store(false, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            }
        },
        // 错误回调
        |err| eprintln!("录音错误: {}", err),
        None,
    )?;

    // ------------------------------------------------------------
    // 第六步：开始录音
    // ------------------------------------------------------------
    stream.play()?;

    // ------------------------------------------------------------
    // 第七步：主循环 - 实时识别
    // ------------------------------------------------------------
    let start_time = std::time::Instant::now();
    let mut last_transcribe_time = std::time::Instant::now();
    let mut all_text = String::new();
    let mut silence_detected_time: Option<std::time::Instant> = None;

    println!("   💬 实时识别中...（开始说话）\n");

    // 循环直到：
    // 1. running 变为 false（检测到静音）
    // 2. 超过最大录音时间
    while running.load(std::sync::atomic::Ordering::SeqCst)
        && start_time.elapsed().as_secs() < max_seconds
    {
        // 等待 200 毫秒
        std::thread::sleep(Duration::from_millis(200));

        // 获取当前音量
        let rms = *last_rms.lock().unwrap();
        let is_silent = rms < SILENCE_THRESHOLD;

        // 静音检测（主线程版本）
        if is_silent {
            if silence_detected_time.is_none() {
                // 开始静音
                silence_detected_time = Some(std::time::Instant::now());
            } else if let Some(start) = silence_detected_time {
                let elapsed = start.elapsed().as_secs();
                if elapsed >= 1 {
                    // 1秒静音
                    println!("\n   ⏹️  停止说话{}秒，结束录音", elapsed);
                    break;
                }
            }
        } else {
            // 有声音，清除静音计时
            silence_detected_time = None;
        }

        // ------------------------------------------------------------
        // 实时识别：每 3 秒识别一次已录制的音频
        // ------------------------------------------------------------
        if last_transcribe_time.elapsed().as_secs() >= 3 {
            last_transcribe_time = std::time::Instant::now();

            // 获取已录制的音频
            let current_samples = samples.lock().unwrap().clone();

            // 只有录够了 1 秒以上的音频才识别
            if current_samples.len() > SAMPLE_RATE as usize {
                print!("\r   🔄 正在识别... ");
                std::io::Write::flush(&mut std::io::stdout()).ok();

                // 调用识别函数
                if let Ok(text) = recognize_partial(ctx, &current_samples) {
                    if !text.is_empty() {
                        print!("\r   💬 {}", text);
                        std::io::Write::flush(&mut std::io::stdout()).ok();
                        all_text = text;
                    }
                }
            }
        }
    }

    // 关闭录音流
    drop(stream);

    // ------------------------------------------------------------
    // 第八步：最终识别
    // ------------------------------------------------------------
    let result = samples.lock().unwrap().clone();
    let duration = result.len() as f32 / SAMPLE_RATE as f32;
    println!("\n   采集到 {} 个样本 ({:.1}秒)", result.len(), duration);

    // 如果之前有实时识别结果，直接返回
    if !all_text.is_empty() {
        return Ok(all_text);
    }

    // 否则进行最终识别
    recognize(ctx, &result)
}

// ============================================================================
// Whisper 识别函数
// ============================================================================

/// 使用 Whisper 识别音频（最终完整识别）
///
/// 参数：
/// - ctx: Whisper 模型上下文
/// - samples: 音频样本（f32 数组）
///
/// 返回：识别到的文字
fn recognize(ctx: &WhisperContext, samples: &[f32]) -> Result<String> {
    // 创建 Whisper 状态
    // 状态包含了识别过程中的临时数据
    let mut state = ctx.create_state().context("创建 Whisper 状态失败")?;

    // 创建识别参数
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });

    // 设置语言为中文
    params.set_language(Some("zh"));

    // 设置线程数（4个线程应该够用）
    params.set_n_threads(4);

    // 关闭各种输出
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    // 执行完整识别
    state.full(params, samples).context("Whisper 识别失败")?;

    // 获取识别结果
    let num_segments = state.full_n_segments();
    let mut text = String::new();
    for i in 0..num_segments {
        let segment = state
            .get_segment(i)
            .ok_or_else(|| anyhow::anyhow!("获取分段失败"))?;
        text.push_str(segment.to_str()?);
    }

    Ok(text)
}

/// 实时识别片段（用于录音过程中）
/// 和 recognize() 几乎一样，但返回结果更快
fn recognize_partial(ctx: &WhisperContext, samples: &[f32]) -> Result<String> {
    let mut state = ctx.create_state()?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("zh"));
    params.set_n_threads(4);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    state.full(params, samples)?;

    let num_segments = state.full_n_segments();
    let mut text = String::new();
    for i in 0..num_segments {
        let segment = state
            .get_segment(i)
            .ok_or_else(|| anyhow::anyhow!("获取分段失败"))?;
        text.push_str(segment.to_str()?);
    }

    Ok(text)
}

// ============================================================================
// 剪贴板和粘贴函数
// ============================================================================

/// 将文字写入 Wayland 剪贴板
///
/// 使用 wl-copy 命令（来自 wl-clipboard 包）
/// 这是 Linux Wayland 桌面环境的剪贴板工具
fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut child = Command::new("wl-copy")
        .arg("--")
        .arg(text)
        .spawn()
        .context("wl-copy 执行失败，请确认已安装 wl-clipboard")?;
    child.wait()?;
    Ok(())
}

/// 模拟 Ctrl+V 粘贴到当前光标位置
///
/// 使用 wtype 命令模拟按键
/// wtype 是 Linux 上的按键模拟工具
fn paste_to_cursor() -> Result<()> {
    // 等待一小段时间，确保剪贴板准备好
    std::thread::sleep(Duration::from_millis(150));

    // 模拟按下 Ctrl+V
    // -M ctrl: 按住 Ctrl 修饰键
    // -k v: 按 V 键
    // -m ctrl: 释放 Ctrl 修饰键
    let status = Command::new("wtype")
        .args(["-M", "ctrl", "-k", "v", "-m", "ctrl"])
        .status()
        .context("wtype 执行失败")?;

    if !status.success() {
        eprintln!("⚠️  wtype 无法模拟按键，请手动按 Ctrl+V 粘贴");
    }
    Ok(())
}

// ============================================================================
// 代码解读总结
// ============================================================================
/*
 * 整个程序的工作流程：
 *
 * 1. main() - 主函数
 *    ├── 加载 Whisper 模型
 *    ├── 调用 record_and_recognize() 录音+识别
 *    ├── 调用 copy_to_clipboard() 复制到剪贴板
 *    └── 调用 paste_to_cursor() 粘贴
 *
 * 2. record_and_recognize() - 核心功能
 *    ├── 获取麦克风设备
 *    ├── 配置音频参数（16kHz 单声道）
 *    ├── 创建录音流
 *    ├── 循环录音：
 *    │   ├── 实时检测音量（RMS）
 *    │   ├── 检测静音自动结束
 *    │   └── 每3秒进行一次语音识别
 *    └── 返回识别结果
 *
 * 3. recognize() / recognize_partial() - Whisper 识别
 *    ├── 创建识别参数
 *    ├── 设置语言为中文
 *    ├── 执行识别
 *    └── 提取识别文本
 *
 * 4. copy_to_clipboard() - 复制到剪贴板
 *    └── 使用 wl-copy 命令
 *
 * 5. paste_to_cursor() - 模拟粘贴
 *    └── 使用 wtype 模拟 Ctrl+V
 *
 *
 * 关键技术点：
 * - cpal: 跨平台的音频处理库
 * - whisper-rs: Whisper 的 Rust 绑定
 * - Arc<Mutex<>>: 线程间共享数据
 * - AtomicBool: 线程间共享布尔值
 * - RMS: 均方根，计算音量的一种方式
 */
