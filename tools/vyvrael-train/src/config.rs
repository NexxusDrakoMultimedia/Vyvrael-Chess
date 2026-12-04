// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! The training configuration: what the trainer is told for a net.
//!
//! The network is the one of `docs/NNUE.md`: 768 inputs for each point of
//! view, one hidden layer shared by both, squared clipped ReLU, one
//! output, with the side to move's half first. The quantisation and the
//! scale are the engine's own constants, so a net trained here is one
//! [`crate::export`] may turn into a net file.
//!
//! The target of a position is
//! `wdl * result + (1 - wdl) * sigmoid(score / SCALE)`, the loss the
//! squared error of the output's sigmoid against it, the optimiser AdamW
//! with the trainer's default parameters.
//!
//! Everything a run depends on is in [`TrainConfig`], and
//! [`TrainConfig::describe`] names each value, so a run can be recorded
//! and repeated. The records are read in the file's order, over and over;
//! their order is the seeded shuffle of `vyvrael-data records`. The only
//! randomness here is the weights' initial values, from
//! [`TrainConfig::seed`].

use bullet_lib::game::inputs::Chess768;
use bullet_lib::nn::optimiser::{AdamW, AdamWOptimiser};
use bullet_lib::trainer::save::SavedFormat;
use bullet_lib::trainer::schedule::{TrainingSchedule, TrainingSteps, lr, wdl};
use bullet_lib::trainer::settings::LocalSettings;
use bullet_lib::value::{NoOutputBuckets, ValueTrainer, ValueTrainerBuilder, loader};

use vyvrael::eval::nnue::{INPUTS, MAX_HIDDEN, QA, QB, SCALE};
use vyvrael::rng::DEFAULT_SEED;

/// Whether this build can train: the trainer needs a GPU backend, which
/// is the crate's `rocm` feature. Without it the trainer is built on a
/// stand-in that holds the weights and cannot compute.
pub const CAN_TRAIN: bool = cfg!(feature = "rocm");

/// The bytes of one training record (`vyvrael-data records`).
pub const RECORD_BYTES: u64 = 32;

/// The trainer, as configured here.
pub type Trainer = ValueTrainer<AdamWOptimiser, Chess768, NoOutputBuckets>;

/// Everything a training run depends on, besides the records.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainConfig {
    /// The net's name: checkpoints are `<name>-<superbatch>`.
    pub net_id: String,
    /// The hidden layer's width.
    pub hidden: usize,
    /// The seed of the weights' initial values.
    pub seed: u64,
    /// Positions in a batch.
    pub batch_size: usize,
    /// Batches in a superbatch.
    pub batches_per_superbatch: usize,
    /// Superbatches in the run.
    pub superbatches: usize,
    /// The learning rate at the start.
    pub lr_start: f32,
    /// What the learning rate is multiplied by at each drop.
    pub lr_gamma: f32,
    /// Superbatches between drops of the learning rate.
    pub lr_step: usize,
    /// The game result's share of the target, from 0 to 1.
    pub wdl: f32,
    /// A checkpoint is saved every this many superbatches, and at the end.
    pub save_rate: usize,
    /// Threads that prepare batches.
    pub threads: usize,
}

impl TrainConfig {
    /// The configuration of the first net (`docs/NNUE.md`): 128 hidden
    /// units, the default seed, the result at 0.3 of the target, and the
    /// trainer's own example schedule: batches of 16,384, superbatches of
    /// 6,104 batches (100,007,936 positions, one pass over the full
    /// data), 40 of them, the learning rate 0.001 divided by ten every 18.
    #[must_use]
    pub fn first_net() -> Self {
        Self {
            net_id: "vyvrael".to_owned(),
            hidden: 128,
            seed: u64::from(DEFAULT_SEED),
            batch_size: 16_384,
            batches_per_superbatch: 6104,
            superbatches: 40,
            lr_start: 0.001,
            lr_gamma: 0.1,
            lr_step: 18,
            wdl: 0.3,
            save_rate: 10,
            threads: 4,
        }
    }

    /// What is wrong with the configuration, if anything: a value the
    /// trainer would panic on or the export could not take.
    ///
    /// # Errors
    ///
    /// Returns the first problem found, as a sentence.
    pub fn check(&self) -> Result<(), String> {
        let name_ok = !self.net_id.is_empty()
            && self
                .net_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.');
        if !name_ok {
            return Err(format!(
                "the net's name `{}` must be letters, digits, `_` and `.` (no `-`, which \
                 separates the name from the superbatch)",
                self.net_id
            ));
        }
        if !(1..=MAX_HIDDEN).contains(&self.hidden) {
            return Err(format!(
                "the hidden width {} is not from 1 to {MAX_HIDDEN}",
                self.hidden
            ));
        }
        for (name, value) in [
            ("the batch size", self.batch_size),
            ("the batches in a superbatch", self.batches_per_superbatch),
            ("the superbatches", self.superbatches),
            ("the learning rate's step", self.lr_step),
            ("the save rate", self.save_rate),
            ("the threads", self.threads),
        ] {
            if value == 0 {
                return Err(format!("{name} must be at least 1"));
            }
        }
        // The trainer refuses a run whose positions do not fit a count.
        let fits = self
            .batch_size
            .checked_mul(self.batches_per_superbatch)
            .and_then(|positions| positions.checked_mul(self.superbatches))
            .is_some_and(|positions| u64::try_from(positions).is_ok());
        if !fits || self.superbatches == usize::MAX {
            return Err(format!(
                "the superbatches {} are too many: the positions read do not fit",
                self.superbatches
            ));
        }
        if self.threads > usize::from(u8::MAX) {
            return Err(format!("the threads must be at most {}", u8::MAX));
        }
        if !(self.lr_start > 0.0 && self.lr_start.is_finite()) {
            return Err(format!(
                "the learning rate {} is not above 0",
                self.lr_start
            ));
        }
        if !(self.lr_gamma > 0.0 && self.lr_gamma <= 1.0) {
            return Err(format!(
                "the learning rate's factor {} is not above 0 and at most 1",
                self.lr_gamma
            ));
        }
        if !(0.0..=1.0).contains(&self.wdl) {
            return Err(format!(
                "the result's share {} is not from 0 to 1",
                self.wdl
            ));
        }
        Ok(())
    }

    /// The positions the run reads: batch size, times batches, times
    /// superbatches.
    #[must_use]
    pub fn positions(&self) -> u64 {
        self.batch_size as u64 * self.batches_per_superbatch as u64 * self.superbatches as u64
    }

    /// Every value of the configuration by name, in a fixed order, as a
    /// run's record prints them.
    #[must_use]
    pub fn describe(&self) -> Vec<(&'static str, String)> {
        vec![
            ("net", self.net_id.clone()),
            (
                "architecture",
                format!("{INPUTS} -> {} x 2 -> 1, SCReLU", self.hidden),
            ),
            ("quantisation", format!("QA {QA}, QB {QB}, scale {SCALE}")),
            ("inputs", "Chess768".to_owned()),
            (
                "optimiser",
                "AdamW (decay 0.01, beta1 0.9, beta2 0.999, weights within 1.98)".to_owned(),
            ),
            (
                "loss",
                "squared error of sigmoid(output) against the target".to_owned(),
            ),
            (
                "target",
                format!(
                    "{} * result + {} * sigmoid(score / {SCALE})",
                    self.wdl,
                    1.0 - self.wdl
                ),
            ),
            ("seed", format!("{:#x}", self.seed)),
            ("batch size", self.batch_size.to_string()),
            (
                "batches per superbatch",
                self.batches_per_superbatch.to_string(),
            ),
            ("superbatches", self.superbatches.to_string()),
            ("positions read", self.positions().to_string()),
            (
                "learning rate",
                format!(
                    "{} times {} every {} superbatches",
                    self.lr_start, self.lr_gamma, self.lr_step
                ),
            ),
            ("save rate", self.save_rate.to_string()),
            ("threads", self.threads.to_string()),
        ]
    }

    /// The trainer's schedule for this configuration.
    #[must_use]
    pub fn schedule(&self) -> TrainingSchedule<lr::StepLR, wdl::ConstantWDL> {
        TrainingSchedule {
            net_id: self.net_id.clone(),
            eval_scale: SCALE as f32,
            steps: TrainingSteps {
                batch_size: self.batch_size,
                batches_per_superbatch: self.batches_per_superbatch,
                start_superbatch: 1,
                end_superbatch: self.superbatches,
            },
            wdl_scheduler: wdl::ConstantWDL { value: self.wdl },
            lr_scheduler: lr::StepLR {
                start: self.lr_start,
                gamma: self.lr_gamma,
                step: self.lr_step,
            },
            save_rate: self.save_rate,
        }
    }

    /// The trainer for this configuration, its weights at their initial
    /// values.
    ///
    /// # Panics
    ///
    /// Panics if the trainer cannot be set up on the first GPU, or on the
    /// stand-in of a build without one.
    #[must_use]
    pub fn trainer(&self) -> Trainer {
        let hidden = self.hidden;
        let (qa, qb) = (QA as i16, QB as i16);
        ValueTrainerBuilder::default()
            .dual_perspective()
            .optimiser(AdamW)
            .inputs(Chess768)
            .seed(self.seed)
            // The order and the quantisation of `quantised.bin`, which
            // the export reads: the engine's payload.
            .save_format(&[
                SavedFormat::id("l0w").round().quantise::<i16>(qa),
                SavedFormat::id("l0b").round().quantise::<i16>(qa),
                SavedFormat::id("l1w").round().quantise::<i16>(qb),
                SavedFormat::id("l1b").round().quantise::<i16>(qa * qb),
            ])
            .loss_fn(|output, target| output.sigmoid().squared_error(target))
            .build(move |builder, stm_inputs, ntm_inputs| {
                let l0 = builder.new_affine("l0", INPUTS, hidden);
                let l1 = builder.new_affine("l1", 2 * hidden, 1);
                let stm_hidden = l0.forward(stm_inputs).screlu();
                let ntm_hidden = l0.forward(ntm_inputs).screlu();
                l1.forward(stm_hidden.concat(ntm_hidden))
            })
    }

    /// Trains on the records file `records`, writing checkpoints under
    /// the directory `output`: `<output>/<net>-<superbatch>/quantised.bin`
    /// and the trainer's own state beside it. The trainer prints its
    /// progress on standard output.
    ///
    /// # Panics
    ///
    /// Panics if the trainer fails: no GPU, or an optimiser state or loss
    /// log it cannot write. A `quantised.bin` or `raw.bin` it cannot
    /// write (a full disk, a weight that does not fit 16 bits) it only
    /// reports on standard output, and goes on: the caller checks
    /// afterwards that the last network is there, and checks first what
    /// can be checked first.
    pub fn train(&self, records: &str, output: &str) {
        let settings = LocalSettings {
            threads: self.threads,
            test_set: None,
            output_directory: output,
            batch_queue_size: 64,
        };
        let data = loader::DirectSequentialDataLoader::new(&[records]);
        self.trainer().run(&self.schedule(), &settings, &data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{from_quantised, quantised_len};

    #[test]
    fn the_first_net_is_the_decided_one() {
        let config = TrainConfig::first_net();
        assert_eq!(config.check(), Ok(()));
        assert_eq!(config.hidden, 128);
        assert_eq!(config.seed, 0x3103_1996);
        assert!((config.wdl - 0.3).abs() < f32::EPSILON);
        // A superbatch is one pass over the full run's positions.
        assert_eq!(
            config.batch_size * config.batches_per_superbatch,
            100_007_936
        );
        assert_eq!(config.positions(), 4_000_317_440);

        let schedule = config.schedule();
        assert_eq!(schedule.net_id, "vyvrael");
        assert!((schedule.eval_scale - 400.0).abs() < f32::EPSILON);
        assert_eq!(schedule.steps.start_superbatch, 1);
        assert_eq!(schedule.steps.end_superbatch, 40);
        assert!((schedule.wdl(0, 1) - 0.3).abs() < f32::EPSILON);
        assert!((schedule.wdl(6103, 40) - 0.3).abs() < f32::EPSILON);
        // The rate drops after superbatches 18 and 36.
        for (superbatch, rate) in [(1, 1e-3), (18, 1e-3), (19, 1e-4), (36, 1e-4), (37, 1e-5)] {
            assert!(
                (schedule.lr(0, superbatch) - rate).abs() < rate * 1e-4,
                "superbatch {superbatch}"
            );
        }
        // Checkpoints at 10, 20, 30 and 40.
        let saved: Vec<usize> = (1..=40).filter(|&s| schedule.should_save(s)).collect();
        assert_eq!(saved, [10, 20, 30, 40]);
    }

    #[test]
    fn the_description_names_every_value() {
        let lines = TrainConfig::first_net().describe();
        let text: Vec<String> = lines
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        assert_eq!(
            text,
            [
                "net: vyvrael",
                "architecture: 768 -> 128 x 2 -> 1, SCReLU",
                "quantisation: QA 255, QB 64, scale 400",
                "inputs: Chess768",
                "optimiser: AdamW (decay 0.01, beta1 0.9, beta2 0.999, weights within 1.98)",
                "loss: squared error of sigmoid(output) against the target",
                "target: 0.3 * result + 0.7 * sigmoid(score / 400)",
                "seed: 0x31031996",
                "batch size: 16384",
                "batches per superbatch: 6104",
                "superbatches: 40",
                "positions read: 4000317440",
                "learning rate: 0.001 times 0.1 every 18 superbatches",
                "save rate: 10",
                "threads: 4",
            ]
        );
    }

    #[test]
    fn a_configuration_the_trainer_could_not_take_is_refused() {
        let first = TrainConfig::first_net();
        let with = |change: fn(&mut TrainConfig)| {
            let mut config = first.clone();
            change(&mut config);
            config.check()
        };
        assert!(with(|c| c.net_id = String::new()).is_err());
        assert!(with(|c| c.net_id = "a-b".to_owned()).is_err());
        assert!(with(|c| c.net_id = "a/b".to_owned()).is_err());
        assert_eq!(with(|c| c.net_id = "net_0.4".to_owned()), Ok(()));
        assert!(with(|c| c.hidden = 0).is_err());
        assert!(with(|c| c.hidden = MAX_HIDDEN + 1).is_err());
        assert_eq!(with(|c| c.hidden = MAX_HIDDEN), Ok(()));
        assert!(with(|c| c.batch_size = 0).is_err());
        assert!(with(|c| c.batches_per_superbatch = 0).is_err());
        assert!(with(|c| c.superbatches = 0).is_err());
        assert!(with(|c| c.superbatches = usize::MAX).is_err());
        assert!(with(|c| c.superbatches = usize::MAX / 100_007_936 + 1).is_err());
        assert_eq!(with(|c| c.superbatches = usize::MAX / 100_007_936), Ok(()));
        assert!(with(|c| c.lr_step = 0).is_err());
        assert!(with(|c| c.save_rate = 0).is_err());
        assert!(with(|c| c.threads = 0).is_err());
        assert!(with(|c| c.threads = 256).is_err());
        assert_eq!(with(|c| c.threads = 255), Ok(()));
        assert!(with(|c| c.lr_start = 0.0).is_err());
        assert!(with(|c| c.lr_start = f32::NAN).is_err());
        assert!(with(|c| c.lr_gamma = 0.0).is_err());
        assert!(with(|c| c.lr_gamma = 1.5).is_err());
        assert!(with(|c| c.wdl = -0.1).is_err());
        assert!(with(|c| c.wdl = 1.1).is_err());
        assert!(with(|c| c.wdl = f32::NAN).is_err());
        assert_eq!(with(|c| c.wdl = 0.0), Ok(()));
        assert_eq!(with(|c| c.wdl = 1.0), Ok(()));
    }

    /// The quantised file of a trainer that has not trained.
    fn initial(config: &TrainConfig, name: &str) -> Vec<u8> {
        let path =
            std::env::temp_dir().join(format!("vyvrael-train-{}-{name}.bin", std::process::id()));
        let _ = std::fs::remove_file(&path);
        config
            .trainer()
            .save_quantised(path.to_str().unwrap())
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        bytes
    }

    #[test]
    fn what_the_trainer_saves_is_what_the_export_reads() {
        for hidden in [16, 128] {
            let config = TrainConfig {
                hidden,
                ..TrainConfig::first_net()
            };
            let bytes = initial(&config, &format!("initial-{hidden}"));
            assert_eq!(bytes.len(), quantised_len(hidden));
            let net = from_quantised(&bytes).unwrap();
            assert_eq!(net.hidden(), hidden);
            // The weights are there, and the biases start at zero.
            assert!(net.feature_weights().iter().any(|&weight| weight != 0));
            assert!(net.output_weights().iter().any(|&weight| weight != 0));
            assert!(net.feature_biases().iter().all(|&bias| bias == 0));
            assert_eq!(net.output_bias(), 0);
        }
    }

    #[test]
    fn the_seed_names_the_initial_weights() {
        let config = TrainConfig {
            hidden: 16,
            ..TrainConfig::first_net()
        };
        let first = initial(&config, "seed-a");
        assert_eq!(first, initial(&config, "seed-b"));
        let other = TrainConfig {
            seed: config.seed + 1,
            ..config
        };
        assert_ne!(first, initial(&other, "seed-c"));
    }
}
