export type StoryStatus = 'ongoing' | 'completed' | 'hiatus';

export const storyStatusLabels: Record<StoryStatus, string> = {
    ongoing: 'Ongoing',
    completed: 'Completed',
    hiatus: 'On hiatus',
};
