import React from 'react';
import { LineChart, Line, BarChart, Bar, PieChart, Pie, XAxis, YAxis, CartesianGrid, Tooltip, Legend, ResponsiveContainer, Cell } from 'recharts';

interface CostPoint { month: string; actual: number; budget: number; }
interface TradePoint { name: string; value: number; color: string; }
interface ProgressPoint { name: string; completed: number; total: number; }

// The data is required and is never invented: each chart shows an empty state until the
// server returns rows for it (see `GET /api/stats`).
interface Props {
  costData: CostPoint[];
  tradeBreakdown: TradePoint[];
  projectProgress: ProgressPoint[];
}

function ChartEmpty({ message }: { message: string }) {
  return <p className="text-sm text-gray-500 py-16 text-center">{message}</p>;
}

export const DashboardCharts: React.FC<Props> = ({
  costData,
  tradeBreakdown,
  projectProgress,
}) => {
  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <div className="bg-white p-5 rounded-lg border border-gray-200">
        <h4 className="font-semibold text-gray-900 mb-4">Cost Trend</h4>
        {costData.length === 0 ? <ChartEmpty message="No cost history yet. Purchase orders appear here by month." /> : (
          <ResponsiveContainer width="100%" height={250}>
          <LineChart data={costData}>
            <CartesianGrid strokeDasharray="3 3" stroke="#f3f4f6" />
            <XAxis dataKey="month" tick={{ fontSize: 12 }} />
            <YAxis tick={{ fontSize: 12 }} />
            <Tooltip />
            <Legend />
            <Line type="monotone" dataKey="actual" stroke="#3b82f6" strokeWidth={2} dot={{ r: 4 }} name="Actual Cost" />
            <Line type="monotone" dataKey="budget" stroke="#9ca3af" strokeWidth={2} strokeDasharray="5 5" dot={{ r: 4 }} name="Budget" />
          </LineChart>
        </ResponsiveContainer>
        )}
      </div>

      <div className="bg-white p-5 rounded-lg border border-gray-200">
        <h4 className="font-semibold text-gray-900 mb-4">Trade Breakdown</h4>
        {tradeBreakdown.length === 0 ? <ChartEmpty message="No trade data yet. Add estimate lines with a trade." /> : (
          <ResponsiveContainer width="100%" height={250}>
          <PieChart>
            <Pie
              data={tradeBreakdown}
              cx="50%"
              cy="50%"
              innerRadius={60}
              outerRadius={90}
              paddingAngle={2}
              dataKey="value"
            >
              {tradeBreakdown.map((entry, index) => (
                <Cell key={`cell-${index}`} fill={entry.color} />
              ))}
            </Pie>
            <Tooltip />
            <Legend />
          </PieChart>
        </ResponsiveContainer>
        )}
      </div>

      <div className="bg-white p-5 rounded-lg border border-gray-200 col-span-1 lg:col-span-2">
        <h4 className="font-semibold text-gray-900 mb-4">Project Progress</h4>
        {projectProgress.length === 0 ? <ChartEmpty message="No active projects yet." /> : (
          <ResponsiveContainer width="100%" height={200}>
          <BarChart data={projectProgress} layout="vertical">
            <CartesianGrid strokeDasharray="3 3" stroke="#f3f4f6" />
            <XAxis type="number" domain={[0, 100]} tick={{ fontSize: 12 }} />
            <YAxis dataKey="name" type="category" tick={{ fontSize: 12 }} width={90} />
            <Tooltip />
            <Bar dataKey="completed" fill="#3b82f6" name="Completed %" radius={[0, 4, 4, 0]} />
          </BarChart>
        </ResponsiveContainer>
        )}
      </div>
    </div>
  );
};
