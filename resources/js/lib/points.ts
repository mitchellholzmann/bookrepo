/** A number of points as text, such as 1 point or 5 points. */
export function formatPoints(points: number) {
    return points === 1 ? '1 point' : `${points} points`;
}
