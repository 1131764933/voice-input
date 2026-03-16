# Voice Input (语音输入) - 新手教程

一个可以在 Linux 电脑上通过语音输入文字的工具解放你的双手，不用打字，直接说话就能输入文字！

## 这个项目能做什么？

- ✅ 对着麦克风说话，文字就会输入到光标位置
- ✅ 支持中文语音识别
- ✅ 说话停止后自动结束
- ✅ 完全离线，不用联网
- ✅ 按快捷键一键启动

## 适合谁用？

- 不想打字的人
- 写作时喜欢口述的人
- 需要快速输入大量文字的人
- 任何需要语音转文字的人

## 代码详解

**主程序代码在 `src/main.rs`，里面有非常详细的注释解释每个部分的工作原理。**

如果你想学习这个程序是怎么工作的，直接看代码注释即可。

---

## 第一步：准备环境

### 1.1 安装系统依赖

在终端运行：

```bash
# Ubuntu/Debian
sudo apt update
sudo apt install -y wl-clipboard wtype

# 验证安装
which wl-copy  # 应该显示路径
which wtype    # 应该显示路径
```

### 1.2 安装 Rust（如果没安装）

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

### 1.3 下载 Whisper 模型

```bash
# 创建模型目录
mkdir -p ~/whisper.cpp/models
cd ~/whisper.cpp/models

# 下载模型（约 244MB）
wget https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin
```

> ⚠️ 如果 wget 下载慢，可以试试：
> ```bash
> # 使用镜像或浏览器下载，然后拷贝到目录
> ```

---

## 第二步：下载项目代码

```bash
# 克隆项目
cd ~
git clone https://github.com/你的用户名/voice-input.git
cd voice-input
```

---

## 第三步：编译项目

```bash
# 编译（需要几分钟）
cargo build --release

# 编译成功后，二进制文件在：
# target/release/voice_input
```

---

## 第四步：运行测试

### 方式一：直接运行

```bash
./run.sh
```

### 方式二：设置快捷键（推荐）

1. 打开系统设置 → 键盘 → 快捷键
2. 点击"添加自定义快捷键"
3. 填写：
   - 名称：`语音输入`
   - 命令：`/home/你的用户名/voice-input/run.sh`
   - 快捷键：按 `Alt+V`（或你喜欢的键）
4. 保存

---

## 第五步：使用方法

1. **启动**：按 `Alt+V`（或运行 `./run.sh`）
2. **说话**：对着麦克风说出你想输入的内容
3. **结束**：停止说话后 **1 秒**自动结束，或者等 **9 秒**最长时间
4. **输入**：识别结果会自动粘贴到光标位置

> 💡 小技巧：如果 wtype 无法自动粘贴，需要手动按 `Ctrl+V` 粘贴

---

## 常见问题

### Q: 按快捷键没反应？
A: 检查快捷键设置是否正确，确保命令路径填写完整

### Q: 识别不准？
A: 
- 确保麦克风正常
- 说话声音清晰
- 可以尝试换成更大的模型（medium/large）

### Q: wtype 无法粘贴？
A: 手动按 `Ctrl+V` 粘贴

### Q: 录音时间太短/太长？
A: 修改 `src/main.rs` 中的参数：
```rust
const RECORD_SECONDS: u64 = 9;        // 最长录音时间（秒）
const SILENCE_DURATION_MS: u64 = 1000; // 静音结束时间（毫秒）
```

---

## 配置参数说明

在 `src/main.rs` 中可以修改：

| 参数 | 默认值 | 说明 |
|------|--------|------|
| `MODEL_PATH` | `ggml-small.bin` | 模型文件路径 |
| `SAMPLE_RATE` | `16000` | 采样率 |
| `RECORD_SECONDS` | `9` | 最长录音秒数 |
| `SILENCE_THRESHOLD` | `0.03` | 静音阈值 |
| `SILENCE_DURATION_MS` | `1000` | 静音结束时间(毫秒) |

---

## 项目结构

```
voice-input/
├── src/main.rs      # 主程序代码
├── Cargo.toml      # 项目配置
├── build.rs        # 构建脚本
├── run.sh          # 运行脚本
├── README.md       # 说明文档
└── target/        # 编译输出目录
```

---

## 更新项目

```bash
cd voice-input
git pull
cargo build --release
```

---

## 许可证

MIT License - 随便用！

---

## 感谢

- [Whisper](https://github.com/openai/whisper) - 语音识别模型
- [whisper.cpp](https://github.com/ggerganov/whisper.cpp) - C++ 实现
- [whisper-rs](https://github.com/tazz4843/whisper-rs) - Rust 绑定
