use news_monitor_representation::{
    HourlyCountView, NamedCountView, render_hourly_chart, render_sentiment_chart,
    render_title_keyword_chart, render_topic_chart,
};

use crate::models::AnalyticsSummary;

pub fn sentiment_svg(analytics: &AnalyticsSummary) -> String {
    let totals = analytics
        .sentiments
        .iter()
        .map(|count| NamedCountView {
            label: count.label.clone(),
            count: count.count,
        })
        .collect::<Vec<_>>();
    let by_source = analytics
        .by_source
        .iter()
        .map(|source| {
            (
                source.source.clone(),
                source
                    .sentiments
                    .iter()
                    .map(|count| NamedCountView {
                        label: count.label.clone(),
                        count: count.count,
                    })
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    render_sentiment_chart(&totals, &by_source)
}

pub fn topics_svg(analytics: &AnalyticsSummary) -> String {
    let topics = analytics
        .top_topics
        .iter()
        .map(|topic| NamedCountView {
            label: topic.label.clone(),
            count: topic.count,
        })
        .collect::<Vec<_>>();
    render_topic_chart(&topics)
}

pub fn hourly_svg(analytics: &AnalyticsSummary) -> String {
    let counts = analytics
        .hourly_by_source
        .iter()
        .map(|entry| HourlyCountView {
            hour: entry.hour.clone(),
            source: entry.source.clone(),
            count: entry.count,
        })
        .collect::<Vec<_>>();
    render_hourly_chart(&counts)
}

pub fn keywords_svg(analytics: &AnalyticsSummary) -> String {
    let keywords = analytics
        .top_keywords
        .iter()
        .map(|keyword| NamedCountView {
            label: keyword.label.clone(),
            count: keyword.count,
        })
        .collect::<Vec<_>>();
    render_title_keyword_chart(&keywords)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{NamedCount, SourceAnalytics};

    #[test]
    fn sentiment_chart_renders_source_bars_and_totals() {
        let analytics = AnalyticsSummary {
            analyzed_articles: 3,
            sentiments: vec![
                NamedCount {
                    label: "positive".to_owned(),
                    count: 2,
                },
                NamedCount {
                    label: "negative".to_owned(),
                    count: 1,
                },
            ],
            by_source: vec![SourceAnalytics {
                source: "npr".to_owned(),
                sentiments: vec![NamedCount {
                    label: "positive".to_owned(),
                    count: 2,
                }],
            }],
            top_topics: Vec::new(),
            ..AnalyticsSummary::default()
        };
        let svg = sentiment_svg(&analytics);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("npr"));
        assert!(svg.contains("positive"));
        assert!(svg.contains("2"));
        assert!(svg.contains("stroke-dasharray"));
    }

    #[test]
    fn topic_chart_has_an_empty_state() {
        let svg = topics_svg(&AnalyticsSummary::default());
        assert!(svg.contains("No topic tags yet."));
    }

    #[test]
    fn topic_chart_renders_all_twenty_database_topics() {
        let analytics = AnalyticsSummary {
            top_topics: (0..20)
                .map(|index| NamedCount {
                    label: format!("topic-{index:02}"),
                    count: 20 - index,
                })
                .collect(),
            ..AnalyticsSummary::default()
        };
        let svg = topics_svg(&analytics);
        assert!(svg.contains("topic-19"));
        assert_eq!(svg.matches("<rect x=").count(), 20);
    }

    #[test]
    fn hourly_and_keyword_charts_use_analytics_data() {
        let analytics = AnalyticsSummary {
            hourly_by_source: vec![crate::models::HourlySourceCount {
                hour: "2026-11-27T09:00Z".to_owned(),
                source: "npr".to_owned(),
                count: 4,
            }],
            top_keywords: vec![NamedCount {
                label: "election".to_owned(),
                count: 3,
            }],
            ..AnalyticsSummary::default()
        };
        assert!(hourly_svg(&analytics).contains("NPR"));
        assert!(keywords_svg(&analytics).contains("election"));
    }
}
