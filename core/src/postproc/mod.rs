pub mod caps;
pub mod fillers;
pub mod itn;
pub mod spoken_punct;
pub mod vocab;

pub trait PostProcessor: Send + Sync {
    fn process(&self, text: &str) -> String;
}

#[derive(Clone, Debug)]
pub struct PostConfig {
    pub fillers: bool,
    pub spoken_punctuation: bool,
    pub inverse_text_normalization: bool,
    pub capitalization: bool,
    pub custom_vocabulary_enabled: bool,
    pub custom_vocabulary: Vec<String>,
}

impl Default for PostConfig {
    fn default() -> Self {
        Self {
            fillers: true,
            spoken_punctuation: true,
            inverse_text_normalization: true,
            capitalization: true,
            custom_vocabulary_enabled: true,
            custom_vocabulary: Vec::new(),
        }
    }
}

pub struct PostPipeline {
    config: PostConfig,
    stages: Vec<Box<dyn PostProcessor>>,
}

impl PostPipeline {
    pub fn new(config: PostConfig) -> Self {
        let stages = build_stages(&config);
        Self { config, stages }
    }

    pub fn apply(&self, text: &str) -> String {
        self.stages
            .iter()
            .fold(text.to_string(), |current, stage| stage.process(&current))
    }

    pub fn set_custom_vocabulary(&mut self, words: Vec<String>) {
        self.config.custom_vocabulary = words;
        self.stages = build_stages(&self.config);
    }
}

fn build_stages(config: &PostConfig) -> Vec<Box<dyn PostProcessor>> {
    let mut stages: Vec<Box<dyn PostProcessor>> = Vec::new();
    if config.fillers {
        stages.push(Box::new(fillers::FillerRemover));
    }
    if config.spoken_punctuation {
        stages.push(Box::new(spoken_punct::SpokenPunctuation));
    }
    if config.inverse_text_normalization {
        stages.push(Box::new(itn::InverseTextNormalizer));
    }
    if config.capitalization {
        stages.push(Box::new(caps::Capitalizer));
    }
    if config.custom_vocabulary_enabled {
        stages.push(Box::new(vocab::VocabCorrector::new(
            config.custom_vocabulary.clone(),
        )));
    }
    stages
}

#[derive(Clone, Debug)]
pub(crate) struct WordToken {
    pub leading: String,
    pub core: String,
    pub trailing: String,
}

impl WordToken {
    pub(crate) fn render(&self) -> String {
        format!("{}{}{}", self.leading, self.core, self.trailing)
    }
}

pub(crate) fn split_word(word: &str) -> WordToken {
    let chars: Vec<char> = word.chars().collect();
    let mut start = 0;
    while start < chars.len() && !chars[start].is_alphanumeric() {
        start += 1;
    }
    let mut end = chars.len();
    while end > start && !chars[end - 1].is_alphanumeric() {
        end -= 1;
    }
    WordToken {
        leading: chars[..start].iter().collect(),
        core: chars[start..end].iter().collect(),
        trailing: chars[end..].iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pipeline_runs_all_stages() {
        let pipeline = PostPipeline::new(PostConfig::default());
        assert_eq!(
            pipeline.apply("um hello comma this is uh a test period"),
            "Hello, this is a test."
        );
        assert_eq!(
            pipeline.apply("meeting at seven thirty pm on july fifteenth"),
            "Meeting at 7:30 PM on July 15"
        );
        assert_eq!(
            pipeline.apply("she finished twenty third"),
            "She finished 23rd"
        );
    }

    #[test]
    fn custom_vocabulary_applies_after_other_stages() {
        let mut pipeline = PostPipeline::new(PostConfig::default());
        pipeline.set_custom_vocabulary(vec!["Claude".to_string(), "XVoice".to_string()]);
        assert_eq!(
            pipeline.apply("i met claud yesterday"),
            "I met Claude yesterday"
        );
        assert_eq!(pipeline.apply("i use xvoice daily"), "I use XVoice daily");
    }

    #[test]
    fn disabled_stages_are_skipped() {
        let config = PostConfig {
            fillers: false,
            spoken_punctuation: false,
            inverse_text_normalization: false,
            capitalization: false,
            custom_vocabulary_enabled: false,
            custom_vocabulary: Vec::new(),
        };
        let pipeline = PostPipeline::new(config);
        assert_eq!(
            pipeline.apply("um twenty three comma hello"),
            "um twenty three comma hello"
        );
    }

    #[test]
    fn capitalization_only_when_others_disabled() {
        let config = PostConfig {
            fillers: false,
            spoken_punctuation: false,
            inverse_text_normalization: false,
            capitalization: true,
            custom_vocabulary_enabled: false,
            custom_vocabulary: Vec::new(),
        };
        let pipeline = PostPipeline::new(config);
        assert_eq!(
            pipeline.apply("hello there. i am here"),
            "Hello there. I am here"
        );
    }
}
